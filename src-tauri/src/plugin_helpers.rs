use std::io;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;

use saw_core::{CHANGED_WHILE_SET, Command, ControlsChanged, EffectSlotId, NotRunning, PluginAt, PluginRef, HeldIn, PluginsNotRunning, Project, Session, StripKey, StripRunning, TrackId};
use saw_engine::{BusId, Effect, Instrument, NoteEvent, Placed, PlayingThrough, Stereo};
use saw_plugin_host::link::Helper;
use saw_plugin_host::{Deadline, Edited, Found, Parameter, Pressed, Reply, Request, Setting};

use crate::built_in_effects::BuiltInsFirst;
use crate::effect_helpers::{EffectHelpers, EffectPlaceAndSlot, effect_controls_of, effect_lent_to_open_its_window, effect_lent_to_set, effects_heard, effects_of, slots_of, switches_of};
use crate::effect_start::{HeldBy, RunningEffect, StartsEffects};
use crate::for_the_engine::PlaysPlugins;
use crate::helper_starts::{AfterHandOver, Begun, HandedOver, Started, Starts, Wanted, not_pending};
pub use crate::kept_helper::{A_HELPER_SETTLES_WITHIN, ALL_HELPERS_SETTLE_WITHIN, CONTROLS_ANSWERED_WITHIN};
use crate::kept_helper::{Answered, Helping, KeptHelper, Lent, Look, NotStarted, Taken, ToRestate, sorted};
use crate::kept_helpers::{KeptHelpers, KeptPlugin, recorded_at};
use crate::lent_helpers::{self, Held};
pub use crate::plugin_helper::{PLUGINS_START_WITHIN, Starting, StartsWithin};
use crate::plugin_helper::{EffectInAHelper, InAHelper, asked, effect_started_with_state, started_with_state};
use crate::plugin_scan::now_found;
use crate::track_of;
pub use crate::what_helpers_share::{A_WINDOW_OPENS_WITHIN, HelperChanges, PluginNotice, PluginRead};
use crate::what_helpers_share::{HelperAt, SetOrLent, controls_changed};
pub use crate::what_helpers_share::KnobGrabbed;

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

fn no_window_for(track: TrackId) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, format!("track {} has no running plugin to show", track.0))
}

pub struct PluginHelpers {
    start: HelperStart,
    kept: KeptHelpers,
    effects: EffectHelpers,
    pending: Vec<Wanted>,
    edits_from_outside_the_helpers: EditsFromOutsideTheHelpers,
    turns_handed_over_unshown: bool,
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

fn tracks_in(at: Vec<HelperAt>) -> Vec<TrackId> {
    at.into_iter()
        .filter_map(|at| match at {
            HelperAt::Instrument(track) => Some(track),
            HelperAt::Effect(..) => None,
        })
        .collect()
}

impl PluginHelpers {
    pub fn new(start: HelperStart) -> PluginHelpers {
        PluginHelpers::with_edits_from_outside_the_helpers(start, Box::new(Vec::new))
    }

    pub(crate) fn with_edits_from_outside_the_helpers(start: HelperStart, edits_from_outside_the_helpers: EditsFromOutsideTheHelpers) -> PluginHelpers {
        PluginHelpers { effects: EffectHelpers::default(), start, kept: KeptHelpers::default(), pending: Vec::new(), edits_from_outside_the_helpers, turns_handed_over_unshown: false }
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
        self.kept.keep(HelperAt::Instrument(track), KeptPlugin::Instrument(KeptHelper::new(plugin, helping)));
        outcome
    }

    pub fn follow(&mut self, project: &Project, engine: &mut impl PlaysPlugins) -> Vec<Command> {
        let mut edits = Vec::new();
        loop {
            let started = self.planned(project, engine).started();
            let handed = self.handed_over(project, started, engine);
            edits.extend(handed.edits);
            if handed.after == AfterHandOver::Done {
                return edits;
            }
        }
    }

    pub fn planned_for_another_project(&mut self, project: &Project, engine: &mut impl PlaysPlugins) -> Starts {
        self.effects.forget_the_slots();
        for track in tracks_in(self.kept.lent()) {
            self.stop(track, engine);
        }
        self.effects.stop_the_chains_lent_out(&mut self.kept, engine);
        self.kept.left_for_another_song();
        let starts = self.planned(project, engine);
        self.effects.stop_those_ringing_out();
        starts
    }

    pub fn planned(&mut self, project: &Project, engine: &mut impl PlaysPlugins) -> Starts {
        let kept: Vec<(TrackId, &PluginRef)> = self.kept.instruments().map(|(track, kept)| (track, kept.heading_for())).collect();
        let changes = helper_changes(&kept, &plugins_wanted(project));
        let starting = self.start.starting();
        for track in changes.stop.iter().copied() {
            self.stop(track, engine);
        }
        let reported_changed = tracks_in(self.kept.reported_changed_at());
        let restate = changes.restating_too(tracks_in(self.kept.in_doubt()));
        let asked: Vec<(TrackId, ToRestate)> = restate.into_iter().filter(|track| !reported_changed.contains(track)).map(|track| (track, self.lent_to_restate(project, track))).collect();
        let (mut restates, refused) = sorted(asked);
        let mut wanted = instruments_wanted(project, changes.start.into_iter().chain(refused).chain(reported_changed));
        let (effects_wanted, effects_restated) = self.effects.planned(&mut self.kept, project, engine);
        wanted.extend(effects_wanted);
        restates.extend(effects_restated);
        self.starts_of(wanted, starting).restating(restates)
    }

    fn starts_of(&mut self, wanted: Vec<Wanted>, starting: Starting) -> Starts {
        let fresh = not_pending(wanted, &self.pending);
        self.pending.extend(fresh.iter().cloned());
        Starts::new(self.start.clone(), starting, fresh)
    }

    pub fn handed_over(&mut self, project: &Project, started: Started, engine: &mut impl PlaysPlugins) -> HandedOver {
        let Started { begun, restated } = started;
        let after = if restated.is_empty() { AfterHandOver::Done } else { AfterHandOver::PlanAgain };
        self.all_given_back(restated);
        let mut edits = Vec::new();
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
                    let at = HelperAt::Instrument(track);
                    edits.extend(self.kept.edits_left_by(at, &plugin.id).into_iter().map(recorded_at(at)));
                    let _told_of_through_newly_stopped = self.kept_started(track, plugin, started, engine);
                }
                Begun::Effects(strip, begun) => {
                    let ids_now: Vec<String> = begun.iter().map(|(plugin, _)| plugin.id.clone()).collect();
                    edits.extend(self.effects.edits_left_on(&mut self.kept, strip, &slots_of(project, strip), &ids_now));
                    self.effects.kept_chain(&mut self.kept, strip, begun, switches_of(project, strip), slots_of(project, strip), engine);
                }
            }
        }
        self.turns_handed_over_unshown |= !edits.is_empty();
        HandedOver { after, edits }
    }

    pub fn turns_handed_over_unshown(&mut self) -> bool {
        std::mem::take(&mut self.turns_handed_over_unshown)
    }

    fn already_running(&mut self, wanted: &Wanted) -> bool {
        match wanted {
            Wanted::Instrument(track, plugin) => {
                let at = HelperAt::Instrument(*track);
                let reported_changed = self.kept.reported_changed(at);
                self.kept.at(at).is_some_and(|kept| !reported_changed && *kept.plugin() == *plugin && !kept.wants_a_restart())
            }
            Wanted::Effects(strip, effects) => self.effects.already_running(&mut self.kept, *strip, effects),
        }
    }

    fn instrument_wants_a_restart(&mut self, track: TrackId) -> bool {
        self.kept.at(HelperAt::Instrument(track)).is_none_or(KeptPlugin::wants_a_restart)
    }

    pub fn running_on(&mut self, project: &Project, strip: StripKey) -> StripRunning {
        if self.pending.iter().any(|pending| pending.strip() == strip) {
            return StripRunning::Starting;
        }
        let instrument_wants_it = strip.track().is_some_and(|track| plugin_of(project, track).is_some() && self.instrument_wants_a_restart(track));
        if instrument_wants_it || self.effects.want_a_restart(&mut self.kept, strip) { StripRunning::Down } else { StripRunning::Running }
    }

    pub fn restart(&mut self, project: &Project, strip: StripKey, engine: &mut impl PlaysPlugins) -> Vec<Command> {
        let starts = self.planned_restart(project, strip);
        self.handed_over(project, starts.started(), engine).edits
    }

    pub fn planned_restart(&mut self, project: &Project, strip: StripKey) -> Starts {
        self.pending.retain(|pending| pending.strip() != strip);
        let effects_want_it = self.effects.want_a_restart(&mut self.kept, strip);
        let starting = self.start.restarting();
        let instrument = strip.track().filter(|&track| plugin_of(project, track).is_some() && (self.instrument_wants_a_restart(track) || !effects_want_it));
        let mut wanted = instruments_wanted(project, instrument);
        if effects_want_it {
            wanted.push(Wanted::Effects(strip, effects_of(project, strip).to_vec()));
        }
        self.starts_of(wanted, starting)
    }

    fn lent_to_restate(&mut self, project: &Project, track: TrackId) -> ToRestate {
        let (Some(plugin), Some(kept)) = (plugin_of(project, track), self.kept.at(HelperAt::Instrument(track))) else { return ToRestate::NothingToGive };
        kept.lent_to_restate(plugin)
    }

    fn running(&mut self, track: TrackId) -> io::Result<&mut Helper> {
        self.kept.instrument(track).and_then(KeptHelper::running).ok_or_else(|| no_window_for(track))
    }

    pub fn open_window(&mut self, track: TrackId, title: &str) -> io::Result<()> {
        lent_helpers::window_opened(&Held::of(self), HelperAt::Instrument(track), title).map_err(io::Error::other)?
    }

    pub fn lent_to_open_a_window(&mut self, at: HelperAt) -> io::Result<Lent> {
        match at {
            HelperAt::Instrument(track) => {
                self.running(track)?;
                self.kept.at(at).ok_or_else(|| no_plugin_on(track))?.lent_to_open_its_window()
            }
            HelperAt::Effect(strip, place) => effect_lent_to_open_its_window(&mut self.kept, strip, place),
        }
    }

    pub fn set_controls(&mut self, track: TrackId, settings: &[Setting]) -> io::Result<ControlsChanged> {
        lent_helpers::controls_set(&Held::of(self), |helpers| helpers.instrument_lent(track).map(SetOrLent::Lent), settings).map_err(io::Error::other)
    }

    pub fn set_effect_controls(&mut self, strip: StripKey, place: usize, settings: &[Setting]) -> io::Result<ControlsChanged> {
        lent_helpers::controls_set(&Held::of(self), |helpers| helpers.effect_lent_to_set(strip, place, settings), settings).map_err(io::Error::other)
    }

    pub fn instrument_lent(&mut self, track: TrackId) -> io::Result<Lent> {
        self.kept.at(HelperAt::Instrument(track)).ok_or_else(|| no_plugin_on(track))?.lend()
    }

    pub fn effect_lent_to_set(&mut self, strip: StripKey, place: usize, settings: &[Setting]) -> io::Result<SetOrLent> {
        effect_lent_to_set(&mut self.kept, strip, place, settings)
    }

    pub fn given_back(&mut self, lent: Lent, answered: Answered) -> Option<(HelperAt, Taken)> {
        if self.kept.lent_out(&lent) {
            return self.kept.given_back(lent, answered);
        }
        self.effects.given_back_ringing_out(lent, answered);
        None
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
        self.kept.lent_to_read()
    }

    pub fn lent_to_settle(&mut self) -> Vec<Lent> {
        self.kept.lent_to_settle()
    }

    pub fn lent_to_give_states_back(&mut self) -> Vec<(Lent, Vec<u8>)> {
        self.kept.lent_to_give_states_back()
    }

    pub fn state_of(&mut self, track: TrackId) -> io::Result<Vec<u8>> {
        asked(self.running(track)?, &Request::GetState, |reply| match reply {
            Reply::State { state } => Some(state.clone()),
            _ => None,
        })
    }

    pub fn controls_of(&mut self, track: TrackId) -> io::Result<Vec<Parameter>> {
        self.kept.at(HelperAt::Instrument(track)).ok_or_else(|| no_plugin_on(track))?.controls()
    }

    pub fn effect_controls_of(&mut self, strip: StripKey, place: usize) -> io::Result<Vec<Parameter>> {
        effect_controls_of(&mut self.kept, strip, place)
    }

    pub fn effect_slot_running_at(&mut self, strip: StripKey, place: usize) -> Option<EffectSlotId> {
        self.effects.slot_running_at(strip, place)
    }

    pub fn controls_known(&mut self) -> Vec<PluginRead> {
        let effects = &self.effects;
        let held_in = |at: HelperAt| match at {
            HelperAt::Instrument(track) => Some(HeldIn::Instrument(track)),
            HelperAt::Effect(strip, place) => effects.slot_running_at(strip, place).map(HeldIn::EffectSlot),
        };
        self.kept
            .controls_known(|at| held_in(at).is_some())
            .into_iter()
            .filter_map(|(at, plugin, controls)| Some(PluginRead { held_in: held_in(at)?, plugin, controls }))
            .collect()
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
        let mut edits = self.kept.edits_seen(look);
        edits.extend((self.edits_from_outside_the_helpers)());
        edits
    }

    pub fn effect_knobs_grabbed(&mut self) -> Vec<KnobGrabbed> {
        self.kept.knobs_grabbed()
    }

    pub fn give_back_the_states_curves_let_go(&mut self) {
        let _helpers_held_here_cannot_be_poisoned = lent_helpers::states_given_back_where_curves_let_go(&Held::of(self));
    }

    pub fn window_keys(&mut self) -> Vec<Pressed> {
        self.kept.window_keys()
    }

    pub fn settle(&mut self) -> Vec<Command> {
        lent_helpers::windows_settled(&Held::of(self)).unwrap_or_default()
    }

    pub fn controls_read(&mut self) -> Vec<PluginRead> {
        lent_helpers::controls_read(&Held::of(self)).unwrap_or_default()
    }

    pub fn stop(&mut self, track: TrackId, engine: &mut impl PlaysPlugins) {
        engine.play_built_in(track);
        let _its_helper_stops_as_it_is_dropped = self.kept.taken_off(HelperAt::Instrument(track));
    }

    pub fn any_lent(&self) -> bool {
        self.kept.any_lent()
    }

    pub fn missing(&self) -> Vec<TrackId> {
        tracks_in(self.kept.missing())
    }

    pub fn stopped(&mut self) -> Vec<TrackId> {
        tracks_in(self.kept.stopped())
    }

    fn effects_in(&self, at: Vec<HelperAt>) -> Vec<EffectPlaceAndSlot> {
        at.into_iter().filter_map(|at| self.effects.place_and_slot(at)).collect()
    }

    fn split(&self, at: Vec<HelperAt>) -> (Vec<TrackId>, Vec<EffectPlaceAndSlot>) {
        (tracks_in(at.clone()), self.effects_in(at))
    }

    pub fn stopped_effects(&mut self) -> Vec<(StripKey, usize)> {
        let stopped = self.kept.stopped();
        self.effects_in(stopped).into_iter().map(strip_and_place).collect()
    }

    pub fn slow_to_start(&self) -> Vec<TrackId> {
        tracks_in(self.kept.slow_to_start())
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
        self.effects_in(self.kept.missing()).into_iter().map(strip_and_place).collect()
    }

    pub fn slow_effects(&self) -> Vec<(StripKey, usize)> {
        self.effects_in(self.kept.slow_to_start()).into_iter().map(strip_and_place).collect()
    }

    pub fn starting_effects(&mut self) -> Vec<(StripKey, usize)> {
        let chains = self.pending.iter().filter_map(|wanted| match wanted {
            Wanted::Effects(strip, effects) => Some((*strip, effects.as_slice())),
            Wanted::Instrument(..) => None,
        });
        self.effects.starting(&mut self.kept, chains)
    }

    pub fn not_running(&mut self) -> PluginsNotRunning {
        let starting = self.starting();
        let ((missing, missing_effects), (late, late_effects)) = (self.split(self.kept.missing()), self.split(self.kept.slow_to_start()));
        let starting_effects = self.starting_effects();
        let stopped_at = self.kept.stopped();
        let (stopped, stopped_effects) = self.split(stopped_at);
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
        let _found_plugins_ran_nowhere_to_have_turned = self.handed_over(project, starts.started(), engine);
    }

    pub fn planned_found(&mut self, project: &Project, found: &[Found]) -> Starts {
        let missing: Vec<(TrackId, &PluginRef)> = self.kept.instruments().filter(|(_, kept)| kept.is_not_started()).map(|(track, kept)| (track, kept.plugin())).collect();
        let starting = self.start.starting();
        let mut wanted = instruments_wanted(project, now_found(&missing, found));
        wanted.extend(self.effects.found(&self.kept, project, found));
        self.starts_of(wanted, starting)
    }

    pub fn newly_stopped(&mut self, project: &Project, found: &[Found]) -> Vec<PluginNotice> {
        self.effects.let_go_of_those_rung_out(Instant::now());
        self.kept.newly_stopped(project, found)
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
    use saw_core::{Command, PluginRef, Project, Session, Sound, StripKey, TimeSignature, TrackId};

    use super::{HelperChanges, HelperStart, PLUGINS_START_WITHIN, edits_into, helper_changes, playing_the_mix_through};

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
