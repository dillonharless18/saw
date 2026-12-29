use std::io;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;

use saw_core::{CHANGED_WHILE_SET, Command, ControlsChanged, EffectSlotId, NotRunning, PluginAt, PluginRef, HeldIn, PluginsNotRunning, Project, Session, StripKey, StripRunning, Track, TrackId};
use saw_engine::{BusId, Effect, Instrument, NoteEvent, Placed, PlayingThrough, Stereo};
use saw_plugin_host::link::Helper;
use saw_plugin_host::{Deadline, Edited, Found, Parameter, Pressed, Reply, Request, Setting};

use crate::built_in_effects::BuiltInsFirst;
use crate::effect_helpers::{EffectHelpers, EffectPlaceAndSlot, effects_heard, effects_of, setting_the_effect, slots_of, switches_of};
use crate::effect_start::{HeldBy, RunningEffect, StartsEffects};
use crate::for_the_engine::PlaysPlugins;
use crate::helper_starts::{AfterHandOver, Begun, Started, Starts, Wanted, not_pending};
pub use crate::kept_helper::{A_HELPER_SETTLES_WITHIN, ALL_HELPERS_SETTLE_WITHIN, CONTROLS_ANSWERED_WITHIN};
use crate::kept_helper::{Answered, Helping, KeptHelper, LatencyAndTail, Lent, Look, News, NotStarted, Restating, Taken, ToRestate, sorted};
use crate::lent_helpers::{self, Held};
pub use crate::plugin_helper::{PLUGINS_START_WITHIN, Starting, StartsWithin};
use crate::plugin_helper::{EffectInAHelper, InAHelper, asked, effect_started_with_state, started_with_state};
use crate::plugin_scan::{name_of, now_found};
use crate::track_of;
pub use crate::what_helpers_share::{A_WINDOW_OPENS_WITHIN, ANSWER_ITS_WINDOW, HelperChanges, PluginNotice, PluginRead};
use crate::what_helpers_share::{HelperAt, SetOrLent, controls_changed};
pub use crate::what_helpers_share::KnobGrabbed;

pub fn stopped_notice(plugin: &str, track: &Track) -> String {
    format!("The plugin “{plugin}” on “{}” stopped, so that track is silent. Restart it to hear it again.", track.name)
}

pub fn contents_not_held_notice(plugin: &str, track: &Track) -> String {
    format!("The plugin “{plugin}” on “{}” opened without its saved settings. SAW has kept them in the song: restart the plugin to try again.", track.name)
}

pub fn not_started_notice(plugin: &str, track: &Track, why: &NotStarted) -> String {
    match why {
        NotStarted::TookTooLong => format!("The plugin “{plugin}” on “{}” took too long to start, so that track is silent. {ANSWER_ITS_WINDOW}", track.name),
        NotStarted::Failed(why) => format!(
            "The plugin “{plugin}” on “{}” is missing or could not start ({why}), so that track is silent. Its settings are kept for when it can start. Restart it to try again.",
            track.name
        ),
    }
}

fn named_from<'a>(found: &'a [Found]) -> impl Fn(&'a Track) -> Option<(&'a str, &'a Track)> {
    move |track| Some((name_of(found, &track.instrument.as_ref()?.id), track))
}

struct Silent;

impl Instrument for Silent {
    fn hear(&mut self, _at: usize, _event: NoteEvent) {}

    fn process(&mut self, out: &mut [Stereo]) {
        out.fill(Stereo::SILENCE);
    }

    fn reset(&mut self) {}

    fn latency_frames(&self) -> u32 {
        0
    }
}

type Pair<'a> = (TrackId, &'a PluginRef);

fn same_plugin_in<'a>(list: &[Pair<'a>], (track, plugin): &Pair<'_>) -> Option<&'a PluginRef> {
    list.iter().find(|(t, p)| t == track && p.id == plugin.id).map(|(_, p)| *p)
}

fn tracks_where(list: &[Pair<'_>], other: &[Pair<'_>], keep: impl Fn(Option<&PluginRef>, &PluginRef) -> bool) -> Vec<TrackId> {
    list.iter().filter(|pair| keep(same_plugin_in(other, pair), pair.1)).map(|(track, _)| *track).collect()
}

pub fn helper_changes(kept: &[Pair<'_>], wanted: &[Pair<'_>]) -> HelperChanges<TrackId> {
    HelperChanges {
        stop: tracks_where(kept, wanted, |other, _| other.is_none()),
        start: tracks_where(wanted, kept, |other, _| other.is_none()),
        restate: tracks_where(kept, wanted, |other, plugin| other.is_some_and(|other| other.state != plugin.state)),
    }
}

pub fn edits_into(session: &mut Session, edits: Vec<Command>) -> bool {
    session.edits_taken_one_by_one(edits)
}

pub fn the_windows_settled_into(session: &mut Session, helpers: &mut PluginHelpers) {
    let _a_window_with_no_change_leaves_the_session_as_it_was = edits_into(session, helpers.settle());
}

pub(crate) fn the_windows_settled(plugins: &Mutex<PluginHelpers>) -> Result<Vec<Command>, String> {
    lent_helpers::windows_settled(plugins)
}

pub(crate) fn every_window_settled(plugins: &Mutex<PluginHelpers>) -> Result<Vec<Command>, String> {
    lent_helpers::windows_settled_once_all_are_back(plugins)
}

fn recorded_at(at: HelperAt) -> impl Fn(PluginRef) -> Command {
    move |plugin| match at {
        HelperAt::Instrument(track) => Command::SetTrackInstrument { track, instrument: Some(plugin) },
        HelperAt::Effect(strip, place) => setting_the_effect(strip, place, plugin),
    }
}

pub fn plugins_wanted(project: &Project) -> Vec<(TrackId, &PluginRef)> {
    project.tracks().iter().filter_map(|track| Some((track.id, track.instrument.as_ref()?))).collect()
}

#[derive(Debug, Clone)]
pub struct HelperStart {
    pub program: PathBuf,
    pub sample_rate: u32,
    pub deadline: Deadline,
    pub starts_within: StartsWithin,
}

impl HelperStart {
    pub fn starting(&self) -> Starting {
        self.starts_within.from_now()
    }

    pub fn restarting(&self) -> Starting {
        self.starts_within.for_a_restart().from_now()
    }

    pub fn built_ins_first(&self) -> BuiltInsFirst<'_, HelperStart> {
        BuiltInsFirst { sample_rate: self.sample_rate, otherwise: self }
    }

    pub fn started(&self, plugin: &PluginRef) -> io::Result<(Helper, InAHelper)> {
        self.started_within(plugin, self.starting())
    }

    pub fn started_effect(&self, plugin: &PluginRef) -> io::Result<(Helper, EffectInAHelper)> {
        self.started_effect_within(plugin, self.starting())
    }

    pub fn started_within(&self, plugin: &PluginRef, starting: Starting) -> io::Result<(Helper, InAHelper)> {
        started_with_state(&self.program, plugin, self.sample_rate, self.deadline, starting.a_plugin_by())
    }

    pub fn started_effect_within(&self, plugin: &PluginRef, starting: Starting) -> io::Result<(Helper, EffectInAHelper)> {
        effect_started_with_state(&self.program, plugin, self.sample_rate, self.deadline, starting.a_plugin_by())
    }
}

impl StartsEffects for HelperStart {
    fn effect_started(&self, plugin: &PluginRef, starting: Starting) -> io::Result<RunningEffect> {
        let (helper, effect) = self.started_effect_within(plugin, starting)?;
        let (wanted_back, held) = (effect.state_wanted_back(), effect.held_by_the_engine());
        Ok(RunningEffect { effect: Box::new(effect), held_by: HeldBy::AHelper(helper, wanted_back, held) })
    }
}

pub struct HeldWhileRendering {
    pub helpers: Vec<Helper>,
    pub through: PlayingThrough,
}

fn could_not_start(plugin: &PluginRef) -> impl FnOnce(io::Error) -> io::Error + '_ {
    move |error| io::Error::other(format!("the plugin “{}” could not start: {error}", plugin.id))
}

pub fn playing_through(project: &Project, tracks: &[TrackId], start: &HelperStart) -> io::Result<HeldWhileRendering> {
    tracks_playing_through(project, tracks, start, start.starting())
}

fn tracks_playing_through(project: &Project, tracks: &[TrackId], start: &HelperStart, starting: Starting) -> io::Result<HeldWhileRendering> {
    let mut held = HeldWhileRendering { helpers: Vec::new(), through: PlayingThrough::default() };
    for &track in tracks {
        if let Some(plugin) = plugin_of(project, track) {
            let (helper, instrument) = start.started_within(plugin, starting).map_err(could_not_start(plugin))?;
            held.helpers.push(helper);
            held.through.instruments.push((track, Box::new(instrument)));
        }
        let chain = held.chain_started(project, StripKey::Track(track), &start.built_ins_first(), starting)?;
        if !chain.is_empty() {
            held.through.effects.push((track, chain));
        }
    }
    Ok(held)
}

pub fn playing_the_mix_through(project: &Project, start: &HelperStart) -> io::Result<HeldWhileRendering> {
    let tracks: Vec<TrackId> = project.tracks().iter().map(|track| track.id).collect();
    let starting = start.starting();
    let mut held = tracks_playing_through(project, &tracks, start, starting)?;
    for bus in project.buses() {
        let chain = held.chain_started(project, StripKey::Bus(bus.id), &start.built_ins_first(), starting)?;
        if !chain.is_empty() {
            held.through.bus_effects.push((BusId(bus.id.0), chain));
        }
    }
    held.through.master_effects = held.chain_started(project, StripKey::Master, &start.built_ins_first(), starting)?;
    Ok(held)
}

impl HeldWhileRendering {
    fn keep(&mut self, held_by: HeldBy) {
        match held_by {
            HeldBy::AHelper(helper, ..) => self.helpers.push(helper),
            HeldBy::InProcess(_) => {}
        }
    }

    fn chain_started(&mut self, project: &Project, strip: StripKey, start: &impl StartsEffects, starting: Starting) -> io::Result<Vec<Box<dyn Effect>>> {
        let mut chain: Vec<Box<dyn Effect>> = Vec::new();
        for (place, plugin) in effects_heard(project, strip) {
            let RunningEffect { effect, held_by } = start.effect_started(plugin, starting).map_err(could_not_start(plugin))?;
            self.keep(held_by);
            chain.push(Placed::boxed(place, &plugin.id, effect));
        }
        Ok(chain)
    }
}

struct Kept {
    track: TrackId,
    helper: KeptHelper<LatencyAndTail>,
    reported_changed: bool,
}

fn no_window_for(track: TrackId) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, format!("track {} has no running plugin to show", track.0))
}

pub struct PluginHelpers {
    start: HelperStart,
    kept: Vec<Kept>,
    effects: EffectHelpers,
    pending: Vec<Wanted>,
    edits_from_outside_the_helpers: EditsFromOutsideTheHelpers,
}

pub(crate) type EditsFromOutsideTheHelpers = Box<dyn FnMut() -> Vec<Command> + Send>;

fn instruments_wanted(project: &Project, tracks: impl IntoIterator<Item = TrackId>) -> Vec<Wanted> {
    tracks.into_iter().filter_map(|track| Some(Wanted::Instrument(track, plugin_of(project, track)?.clone()))).collect()
}

pub fn plugin_of(project: &Project, track: TrackId) -> Option<&PluginRef> {
    track_of(project, track).and_then(|t| t.instrument.as_ref())
}

fn no_plugin_on(track: TrackId) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, format!("track {} plays no plugin", track.0))
}

impl PluginHelpers {
    pub fn new(start: HelperStart) -> PluginHelpers {
        PluginHelpers::with_edits_from_outside_the_helpers(start, Box::new(Vec::new))
    }

    pub(crate) fn with_edits_from_outside_the_helpers(start: HelperStart, edits_from_outside_the_helpers: EditsFromOutsideTheHelpers) -> PluginHelpers {
        PluginHelpers { effects: EffectHelpers::default(), start, kept: Vec::new(), pending: Vec::new(), edits_from_outside_the_helpers }
    }

    pub fn play(&mut self, project: &Project, track: TrackId, engine: &mut impl PlaysPlugins) -> io::Result<()> {
        let starting = self.start.starting();
        self.play_starting(project, track, engine, starting)
    }

    fn play_starting(&mut self, project: &Project, track: TrackId, engine: &mut impl PlaysPlugins, starting: Starting) -> io::Result<()> {
        let plugin = plugin_of(project, track).ok_or_else(|| no_plugin_on(track))?;
        let started = self.start.started_within(plugin, starting);
        self.kept_started(track, plugin.clone(), started, engine)
    }

    fn kept_started(&mut self, track: TrackId, plugin: PluginRef, started: io::Result<(Helper, InAHelper)>, engine: &mut impl PlaysPlugins) -> io::Result<()> {
        self.kept.retain(|kept| kept.track != track);
        let (helping, outcome) = match started {
            Ok((helper, instrument)) => {
                let reported = (instrument.latency_frames(), instrument.tail_frames());
                engine.play_through(track, Box::new(instrument));
                (Helping::Running { helper, reported }, Ok(()))
            }
            Err(error) => {
                engine.play_through(track, Box::new(Silent));
                (Helping::NotStarted(NotStarted::of(&error)), Err(error))
            }
        };
        self.kept.push(Kept { track, helper: KeptHelper::new(plugin, helping), reported_changed: false });
        outcome
    }

    pub fn follow(&mut self, project: &Project, engine: &mut impl PlaysPlugins) {
        loop {
            let started = self.planned(project, engine).started();
            if self.handed_over(project, started, engine) == AfterHandOver::Done {
                return;
            }
        }
    }

    pub fn planned_for_another_project(&mut self, project: &Project, engine: &mut impl PlaysPlugins) -> Starts {
        self.effects.forget_the_slots();
        let lent: Vec<TrackId> = self.kept.iter().filter(|kept| kept.helper.is_lent()).map(|kept| kept.track).collect();
        for track in lent {
            self.stop(track, engine);
        }
        self.effects.stop_the_chains_lent_out(engine);
        for kept in &mut self.kept {
            kept.helper.left_for_another_song();
        }
        self.effects.left_for_another_song();
        let starts = self.planned(project, engine);
        self.effects.stop_those_ringing_out();
        starts
    }

    pub fn planned(&mut self, project: &Project, engine: &mut impl PlaysPlugins) -> Starts {
        let kept: Vec<(TrackId, &PluginRef)> = self.kept.iter().map(|kept| (kept.track, kept.helper.heading_for())).collect();
        let changes = helper_changes(&kept, &plugins_wanted(project));
        let starting = self.start.starting();
        for track in changes.stop.iter().copied() {
            self.stop(track, engine);
        }
        let reported_changed: Vec<TrackId> = self.kept.iter().filter(|kept| kept.reported_changed).map(|kept| kept.track).collect();
        let restate = changes.restating_too(self.kept.iter().filter(|kept| kept.helper.state_in_doubt()).map(|kept| kept.track));
        let asked: Vec<(TrackId, ToRestate)> = restate.into_iter().filter(|track| !reported_changed.contains(track)).map(|track| (track, self.lent_to_restate(project, track))).collect();
        let (mut restates, refused) = sorted(asked);
        let mut wanted = instruments_wanted(project, changes.start.into_iter().chain(refused).chain(reported_changed));
        let (effects_wanted, effects_restated) = self.effects.planned(project, engine);
        wanted.extend(effects_wanted);
        restates.extend(effects_restated);
        self.starts_of(wanted, starting).restating(restates)
    }

    fn starts_of(&mut self, wanted: Vec<Wanted>, starting: Starting) -> Starts {
        let fresh = not_pending(wanted, &self.pending);
        self.pending.extend(fresh.iter().cloned());
        Starts::new(self.start.clone(), starting, fresh)
    }

    pub fn handed_over(&mut self, project: &Project, started: Started, engine: &mut impl PlaysPlugins) -> AfterHandOver {
        let Started { begun, restated } = started;
        let after = if restated.is_empty() { AfterHandOver::Done } else { AfterHandOver::PlanAgain };
        self.all_given_back(restated);
        for begun in begun {
            let wanted = begun.wanted();
            if let Some(place) = self.pending.iter().position(|pending| *pending == wanted) {
                self.pending.remove(place);
            }
            if !wanted.is_still_wanted_by(project) || self.already_running(&wanted) {
                continue;
            }
            match begun {
                Begun::Instrument(track, plugin, started) => {
                    let _told_of_through_newly_stopped = self.kept_started(track, plugin, started, engine);
                }
                Begun::Effects(strip, begun) => self.effects.kept_chain(strip, begun, switches_of(project, strip), slots_of(project, strip), engine),
            }
        }
        after
    }

    fn already_running(&mut self, wanted: &Wanted) -> bool {
        match wanted {
            Wanted::Instrument(track, plugin) => {
                self.kept.iter_mut().find(|kept| kept.track == *track).is_some_and(|kept| !kept.reported_changed && *kept.helper.plugin() == *plugin && !kept.helper.wants_a_restart())
            }
            Wanted::Effects(strip, effects) => self.effects.already_running(*strip, effects),
        }
    }

    fn instrument_wants_a_restart(&mut self, track: TrackId) -> bool {
        self.kept.iter_mut().find(|kept| kept.track == track).is_none_or(|kept| kept.helper.wants_a_restart())
    }

    pub fn running_on(&mut self, project: &Project, strip: StripKey) -> StripRunning {
        if self.pending.iter().any(|pending| pending.strip() == strip) {
            return StripRunning::Starting;
        }
        let instrument_wants_it = strip.track().is_some_and(|track| plugin_of(project, track).is_some() && self.instrument_wants_a_restart(track));
        if instrument_wants_it || self.effects.want_a_restart(strip) { StripRunning::Down } else { StripRunning::Running }
    }

    pub fn restart(&mut self, project: &Project, strip: StripKey, engine: &mut impl PlaysPlugins) {
        let starts = self.planned_restart(project, strip);
        let _a_restart_gives_no_state = self.handed_over(project, starts.started(), engine);
    }

    pub fn planned_restart(&mut self, project: &Project, strip: StripKey) -> Starts {
        self.pending.retain(|pending| pending.strip() != strip);
        let effects_want_it = self.effects.want_a_restart(strip);
        let starting = self.start.restarting();
        let instrument = strip.track().filter(|&track| plugin_of(project, track).is_some() && (self.instrument_wants_a_restart(track) || !effects_want_it));
        let mut wanted = instruments_wanted(project, instrument);
        if effects_want_it {
            wanted.push(Wanted::Effects(strip, effects_of(project, strip).to_vec()));
        }
        self.starts_of(wanted, starting)
    }

    fn lent_to_restate(&mut self, project: &Project, track: TrackId) -> ToRestate {
        let (Some(plugin), Some(kept)) = (plugin_of(project, track), self.kept.iter_mut().find(|kept| kept.track == track)) else { return ToRestate::NothingToGive };
        kept.helper.lent_to_restate(plugin)
    }

    fn running(&mut self, track: TrackId) -> io::Result<&mut Helper> {
        self.kept.iter_mut().find(|kept| kept.track == track).and_then(|kept| kept.helper.running()).ok_or_else(|| no_window_for(track))
    }

    pub fn open_window(&mut self, track: TrackId, title: &str) -> io::Result<()> {
        lent_helpers::window_opened(&Held::of(self), HelperAt::Instrument(track), title).map_err(io::Error::other)?
    }

    pub fn lent_to_open_a_window(&mut self, at: HelperAt) -> io::Result<Lent> {
        match at {
            HelperAt::Instrument(track) => {
                self.running(track)?;
                self.kept_on(track)?.helper.lent_to_open_its_window()
            }
            HelperAt::Effect(strip, place) => self.effects.lent_to_open_its_window(strip, place),
        }
    }

    pub fn set_controls(&mut self, track: TrackId, settings: &[Setting]) -> io::Result<ControlsChanged> {
        lent_helpers::controls_set(&Held::of(self), |helpers| helpers.instrument_lent(track).map(SetOrLent::Lent), settings).map_err(io::Error::other)
    }

    pub fn set_effect_controls(&mut self, strip: StripKey, place: usize, settings: &[Setting]) -> io::Result<ControlsChanged> {
        lent_helpers::controls_set(&Held::of(self), |helpers| helpers.effect_lent_to_set(strip, place, settings), settings).map_err(io::Error::other)
    }

    pub fn instrument_lent(&mut self, track: TrackId) -> io::Result<Lent> {
        self.kept_on(track)?.helper.lend()
    }

    pub fn effect_lent_to_set(&mut self, strip: StripKey, place: usize, settings: &[Setting]) -> io::Result<SetOrLent> {
        self.effects.lent_to_set(strip, place, settings)
    }

    pub fn given_back(&mut self, lent: Lent, answered: Answered) -> Option<(HelperAt, Taken)> {
        let Some(kept) = self.kept.iter_mut().find(|kept| kept.helper.lent_as(&lent)) else { return self.effects.given_back(lent, answered) };
        let taken = kept.helper.back(lent, answered);
        kept.reported_changed |= match &taken {
            Taken::Set(Ok(set)) => set.edits.reported_changed,
            Taken::Restated(restating) => *restating == Restating::Refused,
            Taken::Set(Err(_)) | Taken::Nothing => false,
        };
        Some((HelperAt::Instrument(kept.track), taken))
    }

    pub fn all_given_back(&mut self, answered: impl IntoIterator<Item = (Lent, Answered)>) {
        for (lent, answered) in answered {
            let _a_helper_whose_place_is_gone_is_stopped = self.given_back(lent, answered);
        }
    }

    pub fn controls_were_set(&mut self, lent: Lent, edited: io::Result<Edited>) -> Result<ControlsChanged, String> {
        match self.given_back(lent, Answered::Set(edited)) {
            Some((at, Taken::Set(set))) => set.map(|set| controls_changed(set, recorded_at(at))).map_err(|error| error.to_string()),
            _ => Err(CHANGED_WHILE_SET.to_string()),
        }
    }

    pub fn lent_to_read(&mut self) -> Vec<Lent> {
        let mut lent: Vec<Lent> = self.kept.iter_mut().filter_map(|kept| if kept.helper.wants_reading() { kept.helper.lend().ok() } else { None }).collect();
        lent.extend(self.effects.lent_to_read());
        lent
    }

    pub fn lent_to_settle(&mut self) -> Vec<Lent> {
        let mut lent: Vec<Lent> = self.kept.iter_mut().filter_map(|kept| kept.helper.lend().ok()).collect();
        lent.extend(self.effects.lent_to_settle());
        lent
    }

    pub fn lent_to_give_states_back(&mut self) -> Vec<(Lent, Vec<u8>)> {
        self.effects.lent_to_give_states_back()
    }

    pub fn state_of(&mut self, track: TrackId) -> io::Result<Vec<u8>> {
        asked(self.running(track)?, &Request::GetState, |reply| match reply {
            Reply::State { state } => Some(state.clone()),
            _ => None,
        })
    }

    fn kept_on(&mut self, track: TrackId) -> io::Result<&mut Kept> {
        self.kept.iter_mut().find(|kept| kept.track == track).ok_or_else(|| no_plugin_on(track))
    }

    pub fn controls_of(&mut self, track: TrackId) -> io::Result<Vec<Parameter>> {
        self.kept_on(track)?.helper.controls()
    }


    pub fn effect_controls_of(&mut self, strip: StripKey, place: usize) -> io::Result<Vec<Parameter>> {
        self.effects.controls_of(strip, place)
    }


    pub fn effect_slot_running_at(&mut self, strip: StripKey, place: usize) -> Option<EffectSlotId> {
        self.effects.slot_running_at(strip, place)
    }

    pub fn controls_known(&mut self) -> Vec<PluginRead> {
        let mut known: Vec<PluginRead> = self
            .kept
            .iter_mut()
            .filter_map(|kept| Some(PluginRead { held_in: HeldIn::Instrument(kept.track), plugin: kept.helper.plugin().id.clone(), controls: kept.helper.controls_known()? }))
            .collect();
        known.extend(self.effects.controls_known());
        known
    }

    pub fn open_effect_window(&mut self, strip: StripKey, place: usize, title: &str) -> io::Result<()> {
        lent_helpers::window_opened(&Held::of(self), HelperAt::Effect(strip, place), title).map_err(io::Error::other)?
    }

    pub fn window_edits(&mut self) -> Vec<Command> {
        self.edits_seen(Look::ByTheWatcher)
    }

    pub fn edits_before_another_song(&mut self) -> Vec<Command> {
        self.edits_seen(Look::BeforeAnotherSong)
    }

    fn edits_seen(&mut self, look: Look) -> Vec<Command> {
        let mut edits = Vec::new();
        for kept in &mut self.kept {
            let made = kept.helper.edits_seen(look);
            kept.reported_changed |= made.reported_changed;
            edits.extend(made.plugins.into_iter().map(|plugin| Command::SetTrackInstrument { track: kept.track, instrument: Some(plugin) }));
        }
        edits.extend(self.effects.edits_seen(look));
        edits.extend((self.edits_from_outside_the_helpers)());
        edits
    }

    pub fn effect_knobs_grabbed(&mut self) -> Vec<KnobGrabbed> {
        for kept in &mut self.kept {
            let _an_instruments_knobs_take_no_curves = kept.helper.knobs_grabbed();
        }
        self.effects.knobs_grabbed()
    }

    pub fn give_back_the_states_curves_let_go(&mut self) {
        let _helpers_held_here_cannot_be_poisoned = lent_helpers::states_given_back_where_curves_let_go(&Held::of(self));
    }

    pub fn window_keys(&mut self) -> Vec<Pressed> {
        let mut keys: Vec<Pressed> = self.kept.iter_mut().flat_map(|kept| kept.helper.keys()).collect();
        keys.extend(self.effects.window_keys());
        keys
    }

    pub fn settle(&mut self) -> Vec<Command> {
        lent_helpers::windows_settled(&Held::of(self)).unwrap_or_default()
    }

    pub fn controls_read(&mut self) -> Vec<PluginRead> {
        lent_helpers::controls_read(&Held::of(self)).unwrap_or_default()
    }

    pub fn stop(&mut self, track: TrackId, engine: &mut impl PlaysPlugins) {
        engine.play_built_in(track);
        self.kept.retain(|kept| kept.track != track);
    }

    fn not_started(&self) -> impl Iterator<Item = &Kept> {
        self.kept.iter().filter(|kept| kept.helper.is_not_started())
    }

    pub fn any_lent(&self) -> bool {
        self.kept.iter().any(|kept| kept.helper.is_lent()) || self.effects.any_lent()
    }

    pub fn missing(&self) -> Vec<TrackId> {
        self.not_started().map(|kept| kept.track).collect()
    }

    pub fn stopped(&mut self) -> Vec<TrackId> {
        self.kept.iter_mut().filter_map(|kept| kept.helper.has_stopped().then_some(kept.track)).collect()
    }

    pub fn stopped_effects(&mut self) -> Vec<(StripKey, usize)> {
        self.effects.stopped().into_iter().map(strip_and_place).collect()
    }

    pub fn slow_to_start(&self) -> Vec<TrackId> {
        self.not_started().filter(|kept| kept.helper.took_too_long()).map(|kept| kept.track).collect()
    }

    pub fn starting(&self) -> Vec<TrackId> {
        self.pending
            .iter()
            .filter_map(|wanted| match wanted {
                Wanted::Instrument(track, _) => Some(*track),
                Wanted::Effects(..) => None,
            })
            .collect()
    }

    pub fn missing_effects(&self) -> Vec<(StripKey, usize)> {
        self.effects.missing().into_iter().map(strip_and_place).collect()
    }

    pub fn slow_effects(&self) -> Vec<(StripKey, usize)> {
        self.effects.slow_to_start().into_iter().map(strip_and_place).collect()
    }

    pub fn starting_effects(&mut self) -> Vec<(StripKey, usize)> {
        let chains = self.pending.iter().filter_map(|wanted| match wanted {
            Wanted::Effects(strip, effects) => Some((*strip, effects.as_slice())),
            Wanted::Instrument(..) => None,
        });
        self.effects.starting(chains)
    }

    pub fn not_running(&mut self) -> PluginsNotRunning {
        let (missing, late, starting) = (self.missing(), self.slow_to_start(), self.starting());
        let (missing_effects, late_effects, starting_effects) = (self.effects.missing(), self.effects.slow_to_start(), self.starting_effects());
        let (stopped, stopped_effects) = (self.stopped(), self.effects.stopped());
        let instrument = |track: TrackId, state: NotRunning| (PluginAt::Instrument(track), None, state);
        let effect = |(strip, place, slot): EffectPlaceAndSlot, state: NotRunning| (PluginAt::Effect(strip, place), slot, state);
        let instruments_not_started = missing.into_iter().map(|track| instrument(track, not_started_as(late.contains(&track))));
        let effects_not_started = missing_effects.into_iter().map(|at| effect(at, not_started_as(late_effects.contains(&at))));
        PluginsNotRunning::told_with_slots(
            instruments_not_started
                .chain(starting.into_iter().map(|track| instrument(track, NotRunning::Starting)))
                .chain(stopped.into_iter().map(|track| instrument(track, NotRunning::Stopped)))
                .chain(effects_not_started)
                .chain(starting_effects.into_iter().map(|(strip, place)| effect((strip, place, None), NotRunning::Starting)))
                .chain(stopped_effects.into_iter().map(|at| effect(at, NotRunning::Stopped))),
        )
    }

    pub fn start_found(&mut self, project: &Project, found: &[Found], engine: &mut impl PlaysPlugins) {
        let starts = self.planned_found(project, found);
        let _found_plugins_are_only_started = self.handed_over(project, starts.started(), engine);
    }

    pub fn planned_found(&mut self, project: &Project, found: &[Found]) -> Starts {
        let missing: Vec<(TrackId, &PluginRef)> = self.not_started().map(|kept| (kept.track, kept.helper.plugin())).collect();
        let starting = self.start.starting();
        let mut wanted = instruments_wanted(project, now_found(&missing, found));
        wanted.extend(self.effects.found(project, found));
        self.starts_of(wanted, starting)
    }

    pub fn newly_stopped(&mut self, project: &Project, found: &[Found]) -> Vec<PluginNotice> {
        self.effects.let_go_of_those_rung_out(Instant::now());
        let mut notices = Vec::new();
        for kept in &mut self.kept {
            let Some((_, news)) = kept.helper.untold() else { continue };
            let words = track_of(project, kept.track).and_then(named_from(found)).map(|(plugin, track)| match news {
                News::Stopped => stopped_notice(plugin, track),
                News::NotStarted(why) => not_started_notice(plugin, track, why),
                News::ContentsNotHeld => contents_not_held_notice(plugin, track),
            });
            notices.extend(words.map(|words| PluginNotice { strip: StripKey::Track(kept.track), words }));
        }
        notices.extend(self.effects.newly_stopped(project, found));
        notices
    }
}

fn strip_and_place((strip, place, _): EffectPlaceAndSlot) -> (StripKey, usize) {
    (strip, place)
}

fn not_started_as(took_too_long: bool) -> NotRunning {
    if took_too_long { NotRunning::Late } else { NotRunning::Missing }
}

#[cfg(test)]
mod tests {
    use saw_core::{Command, PluginRef, Project, Session, Sound, StripKey, TimeSignature, Track, TrackId};

    use super::{HelperChanges, HelperStart, PLUGINS_START_WITHIN, contents_not_held_notice, edits_into, helper_changes, not_started_notice, playing_the_mix_through, stopped_notice};
    use crate::kept_helper::NotStarted;

    fn strings(instrument: Option<PluginRef>) -> Track {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let id = project.add_track_playing("Strings", Sound::Synth);
        let mut track = project.tracks().iter().find(|t| t.id == id).cloned().expect("the track just added");
        track.instrument = instrument;
        track
    }

    fn tone() -> PluginRef {
        PluginRef { id: "fake:tone".to_string(), state: vec![1] }
    }

    #[test]
    fn every_edit_is_tried_after_one_is_taken() {
        let mut session = Session::new(Project::demo());
        let taken = edits_into(&mut session, vec![Command::SetTempo { bpm: 90.0 }, Command::SetTempo { bpm: 100.0 }]);
        assert!(taken);
        assert_eq!(session.project().tempo_bpm(), 100.0);
    }

    #[test]
    fn an_edit_refused_does_not_stop_the_edits_after_it() {
        let mut session = Session::new(Project::demo());
        let taken = edits_into(&mut session, vec![Command::SetTempo { bpm: 0.0 }, Command::SetTempo { bpm: 100.0 }]);
        assert!(taken);
        assert_eq!(session.project().tempo_bpm(), 100.0);
    }

    #[test]
    fn the_notice_of_contents_not_held_names_the_plugin_and_its_track_and_says_they_are_kept() {
        assert_eq!(
            contents_not_held_notice("Synthesizer V", &strings(Some(tone()))),
            "The plugin “Synthesizer V” on “Strings” opened without its saved settings. SAW has kept them in the song: restart the plugin to try again."
        );
    }

    #[test]
    fn the_notice_names_the_plugin_that_stopped_and_its_track() {
        assert_eq!(
            stopped_notice("fake:tone", &strings(Some(tone()))),
            "The plugin “fake:tone” on “Strings” stopped, so that track is silent. Restart it to hear it again."
        );
    }

    #[test]
    fn the_notice_of_a_plugin_that_could_not_start_says_why_that_its_track_is_silent_and_its_settings_are_kept() {
        assert_eq!(
            not_started_notice("fake:tone", &strings(Some(tone())), &NotStarted::Failed("no such plugin".to_string())),
            "The plugin “fake:tone” on “Strings” is missing or could not start (no such plugin), so that track is silent. Its settings are kept for when it can start. Restart it to try again."
        );
    }

    #[test]
    fn the_notice_of_a_plugin_that_took_too_long_to_start_says_so_and_that_a_window_of_its_own_may_wait_for_an_answer() {
        assert_eq!(
            not_started_notice("VOCALOID", &strings(Some(tone())), &NotStarted::TookTooLong),
            "The plugin “VOCALOID” on “Strings” took too long to start, so that track is silent. A plugin that shows a window of its own while it loads, such as an update prompt, waits for your answer there. Restart it, then answer that window. Its settings are kept."
        );
    }

    #[test]
    fn a_plugin_wanted_and_kept_alike_changes_nothing() {
        let (tone, track) = (tone(), TrackId(3));
        assert_eq!(helper_changes(&[(track, &tone)], &[(track, &tone)]), HelperChanges::default());
    }

    #[test]
    fn a_plugin_newly_wanted_is_started_and_one_no_longer_wanted_is_stopped() {
        let tone = tone();
        assert_eq!(
            helper_changes(&[(TrackId(1), &tone)], &[(TrackId(2), &tone)]),
            HelperChanges { stop: vec![TrackId(1)], start: vec![TrackId(2)], restate: Vec::new() }
        );
    }

    #[test]
    fn a_track_whose_plugin_changes_is_stopped_and_started_again() {
        let tone = tone();
        let choir = PluginRef { id: "fake:choir".to_string(), ..tone.clone() };
        assert_eq!(
            helper_changes(&[(TrackId(1), &tone)], &[(TrackId(1), &choir)]),
            HelperChanges { stop: vec![TrackId(1)], start: vec![TrackId(1)], restate: Vec::new() }
        );
    }

    #[test]
    fn a_track_whose_plugin_keeps_but_whose_state_changes_is_given_the_state() {
        let (tone, louder) = (tone(), PluginRef { state: vec![2], ..tone() });
        assert_eq!(
            helper_changes(&[(TrackId(1), &tone)], &[(TrackId(1), &louder)]),
            HelperChanges { stop: Vec::new(), start: Vec::new(), restate: vec![TrackId(1)] }
        );
    }

    fn with_no_helper_to_start() -> HelperStart {
        HelperStart {
            program: std::path::PathBuf::from("/no/such/saw-plugin-helper"),
            sample_rate: 48_000,
            deadline: saw_plugin_host::Deadline::Fixed(std::time::Duration::from_secs(1)),
            starts_within: PLUGINS_START_WITHIN,
        }
    }

    fn named_in_the_failure(project: &Project) -> String {
        playing_the_mix_through(project, &with_no_helper_to_start()).err().map(|error| error.to_string()).unwrap_or_default()
    }

    #[test]
    fn the_mix_starts_every_tracks_plugin_instrument_and_effect_and_needs_none_with_no_plugin_anywhere() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let piano = project.add_track_playing("Piano", Sound::Synth);
        let strings = project.add_track_playing("Strings", Sound::Synth);
        assert!(playing_the_mix_through(&project, &with_no_helper_to_start()).is_ok());
        let mut session = Session::new(project);
        session.edit(vec![Command::SetTrackInstrument { track: piano, instrument: Some(PluginRef { id: "fake:tone".to_string(), state: Vec::new() }) }]).unwrap();
        assert!(named_in_the_failure(session.project()).contains("the plugin “fake:tone” could not start"));

        session.edit(vec![Command::SetTrackInstrument { track: piano, instrument: None }]).unwrap();
        session.edit(vec![Command::AddEffect { strip: StripKey::Track(strings), effect: PluginRef { id: "AULowpass".to_string(), state: Vec::new() } }]).unwrap();
        assert!(named_in_the_failure(session.project()).contains("the plugin “AULowpass” could not start"));
    }
}
