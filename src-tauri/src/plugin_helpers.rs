use std::io;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use saw_core::{Command, PluginRef, Project, Session, Track, TrackId};
use saw_engine::{Effect, EngineHandle, Instrument, NoteEvent, PlayingThrough, Stereo};
use saw_plugin_host::link::Helper;
use saw_plugin_host::{Deadline, Found, Pressed, Reply, Request};

use crate::effect_helpers::{EffectHelpers, effects_of};
use crate::plugin_helper::{EffectInAHelper, InAHelper, asked, asked_by, asked_within, effect_started_with_state, started_with_state};
use crate::plugin_scan::{name_of, now_found};
use crate::track_of;

pub fn stopped_notice(plugin: &str, track: &Track) -> String {
    format!("The plugin “{plugin}” on “{}” stopped, so that track is silent. Restart it to hear it again.", track.name)
}

pub fn not_started_notice(plugin: &str, track: &Track, why: &str) -> String {
    format!("The plugin “{plugin}” on “{}” is missing or could not start ({why}), so that track is silent. Its settings are kept for when it can start. Restart it to try again.", track.name)
}

fn named_from<'a>(found: &'a [Found]) -> impl Fn(&'a Track) -> Option<(&'a str, &'a Track)> {
    move |track| Some((name_of(found, &track.instrument.as_ref()?.id), track))
}

struct Silent;

impl Instrument for Silent {
    fn hear(&mut self, _event: NoteEvent) {}

    fn process(&mut self, out: &mut [Stereo]) {
        out.fill(Stereo::SILENCE);
    }

    fn reset(&mut self) {}

    fn latency_frames(&self) -> u32 {
        0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginNotice {
    pub track: TrackId,
    pub words: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HelperChanges {
    pub stop: Vec<TrackId>,
    pub start: Vec<TrackId>,
    pub restate: Vec<TrackId>,
}

type Pair<'a> = (TrackId, &'a PluginRef);

fn same_plugin_in<'a>(list: &[Pair<'a>], (track, plugin): &Pair<'_>) -> Option<&'a PluginRef> {
    list.iter().find(|(t, p)| t == track && p.id == plugin.id).map(|(_, p)| *p)
}

fn tracks_where(list: &[Pair<'_>], other: &[Pair<'_>], keep: impl Fn(Option<&PluginRef>, &PluginRef) -> bool) -> Vec<TrackId> {
    list.iter().filter(|pair| keep(same_plugin_in(other, pair), pair.1)).map(|(track, _)| *track).collect()
}

pub fn helper_changes(kept: &[Pair<'_>], wanted: &[Pair<'_>]) -> HelperChanges {
    HelperChanges {
        stop: tracks_where(kept, wanted, |other, _| other.is_none()),
        start: tracks_where(wanted, kept, |other, _| other.is_none()),
        restate: tracks_where(kept, wanted, |other, plugin| other.is_some_and(|other| other.state != plugin.state)),
    }
}

pub fn edits_into(session: &mut Session, edits: Vec<Command>) -> bool {
    edits.into_iter().fold(false, |any, edit| session.edit(vec![edit]).is_ok() || any)
}

pub fn the_windows_settled_into(session: &mut Session, helpers: &mut PluginHelpers) {
    let _a_window_with_no_change_leaves_the_session_as_it_was = edits_into(session, helpers.settle());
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartsWithin {
    pub a_plugin: Duration,
    pub all_at_once: Duration,
}

pub const PLUGINS_START_WITHIN: StartsWithin = StartsWithin { a_plugin: Duration::from_secs(20), all_at_once: Duration::from_secs(60) };

#[derive(Debug, Clone, Copy)]
pub struct Starting {
    all_by: Instant,
    a_plugin: Duration,
}

impl Starting {
    pub fn a_plugin_by(self) -> Instant {
        self.all_by.min(Instant::now() + self.a_plugin)
    }
}

impl HelperStart {
    pub fn starting(&self) -> Starting {
        Starting { all_by: Instant::now() + self.starts_within.all_at_once, a_plugin: self.starts_within.a_plugin }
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

pub struct HeldWhileRendering {
    pub helpers: Vec<Helper>,
    pub through: PlayingThrough,
}

fn could_not_start(plugin: &PluginRef) -> impl FnOnce(io::Error) -> io::Error + '_ {
    move |error| io::Error::other(format!("the plugin “{}” could not start: {error}", plugin.id))
}

pub fn playing_through(project: &Project, tracks: &[TrackId], start: &HelperStart) -> io::Result<HeldWhileRendering> {
    let mut held = HeldWhileRendering { helpers: Vec::new(), through: PlayingThrough::default() };
    let starting = start.starting();
    for &track in tracks {
        if let Some(plugin) = plugin_of(project, track) {
            let (helper, instrument) = start.started_within(plugin, starting).map_err(could_not_start(plugin))?;
            held.helpers.push(helper);
            held.through.instruments.push((track, Box::new(instrument)));
        }
        let mut chain: Vec<Box<dyn Effect>> = Vec::new();
        for plugin in effects_of(project, track) {
            let (helper, effect) = start.started_effect_within(plugin, starting).map_err(could_not_start(plugin))?;
            held.helpers.push(helper);
            chain.push(Box::new(effect));
        }
        if !chain.is_empty() {
            held.through.effects.push((track, chain));
        }
    }
    Ok(held)
}

type LatencyAndTail = (u32, u32);

pub const A_WINDOW_OPENS_WITHIN: Duration = Duration::from_secs(2);
pub const A_HELPER_SETTLES_WITHIN: Duration = Duration::from_millis(500);

enum Helping {
    Running { helper: Helper, reported: LatencyAndTail, reported_changed: bool },
    NotStarted(String),
}

struct Kept {
    track: TrackId,
    plugin: PluginRef,
    helping: Helping,
    told: bool,
}

fn reported(helper: &mut Helper, by: Instant) -> io::Result<LatencyAndTail> {
    asked_by(helper, &Request::Report, by, |reply| match reply {
        Reply::Report { latency_frames, tail_frames } => Some((*latency_frames, *tail_frames)),
        _ => None,
    })
}

fn restated(helper: &mut Helper, state: &[u8], by: Instant) -> io::Result<LatencyAndTail> {
    asked_by(helper, &Request::SetState { state: state.to_vec() }, by, |reply| matches!(reply, Reply::StateSet).then_some(()))?;
    reported(helper, by)
}

fn no_window_for(track: TrackId) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, format!("track {} has no running plugin to show", track.0))
}

pub struct PluginHelpers {
    start: HelperStart,
    kept: Vec<Kept>,
    effects: EffectHelpers,
}

pub fn plugin_of(project: &Project, track: TrackId) -> Option<&PluginRef> {
    track_of(project, track).and_then(|t| t.instrument.as_ref())
}

fn no_plugin_on(track: TrackId) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, format!("track {} plays no plugin", track.0))
}

impl PluginHelpers {
    pub fn new(start: HelperStart) -> PluginHelpers {
        PluginHelpers { effects: EffectHelpers::new(start.clone()), start, kept: Vec::new() }
    }

    pub fn play(&mut self, project: &Project, track: TrackId, engine: &mut EngineHandle) -> io::Result<()> {
        let starting = self.start.starting();
        self.play_starting(project, track, engine, starting)
    }

    fn play_starting(&mut self, project: &Project, track: TrackId, engine: &mut EngineHandle, starting: Starting) -> io::Result<()> {
        let plugin = plugin_of(project, track).ok_or_else(|| no_plugin_on(track))?;
        let started = self.start.started_within(plugin, starting);
        self.kept.retain(|kept| kept.track != track);
        let (helping, outcome) = match started {
            Ok((helper, instrument)) => {
                let reported = (instrument.latency_frames(), instrument.tail_frames());
                engine.play_through(track, Box::new(instrument));
                (Helping::Running { helper, reported, reported_changed: false }, Ok(()))
            }
            Err(error) => {
                engine.play_through(track, Box::new(Silent));
                (Helping::NotStarted(error.to_string()), Err(error))
            }
        };
        self.kept.push(Kept { track, plugin: plugin.clone(), helping, told: false });
        outcome
    }

    pub fn follow(&mut self, project: &Project, engine: &mut EngineHandle) {
        let kept: Vec<(TrackId, &PluginRef)> = self.kept.iter().map(|kept| (kept.track, &kept.plugin)).collect();
        let changes = helper_changes(&kept, &plugins_wanted(project));
        let starting = self.start.starting();
        for track in changes.stop {
            self.stop(track, engine);
        }
        for track in changes.restate {
            self.restate(project, track, engine, starting);
        }
        let reported_changed: Vec<TrackId> = self.kept.iter().filter(|kept| matches!(kept.helping, Helping::Running { reported_changed: true, .. })).map(|kept| kept.track).collect();
        for track in changes.start.into_iter().chain(reported_changed) {
            let _told_of_through_newly_stopped = self.play_starting(project, track, engine, starting);
        }
        self.effects.follow(project, engine, starting);
    }

    fn instrument_is_down(&mut self, track: TrackId) -> bool {
        self.kept.iter_mut().find(|kept| kept.track == track).is_none_or(|kept| match &mut kept.helping {
            Helping::Running { helper, .. } => helper.has_stopped(),
            Helping::NotStarted(_) => true,
        })
    }

    pub fn restart(&mut self, project: &Project, track: TrackId, engine: &mut EngineHandle) {
        let effects_down = self.effects.is_down(track);
        let starting = self.start.starting();
        if plugin_of(project, track).is_some() && (self.instrument_is_down(track) || !effects_down) {
            let _told_of_through_newly_stopped = self.play_starting(project, track, engine, starting);
        }
        if effects_down {
            self.effects.play(project, track, engine, starting);
        }
    }

    fn restate(&mut self, project: &Project, track: TrackId, engine: &mut EngineHandle, starting: Starting) {
        let (Some(plugin), Some(kept)) = (plugin_of(project, track), self.kept.iter_mut().find(|kept| kept.track == track)) else { return };
        let taken = match &mut kept.helping {
            Helping::Running { helper, reported, .. } => {
                let _edits_made_before_the_state_given_back_are_overtaken = helper.edits();
                restated(helper, &plugin.state, starting.a_plugin_by()).is_ok_and(|now| now == *reported)
            }
            Helping::NotStarted(_) => false,
        };
        if taken {
            kept.plugin = plugin.clone();
        } else {
            let _told_of_through_newly_stopped = self.play_starting(project, track, engine, starting);
        }
    }

    fn running(&mut self, track: TrackId) -> io::Result<&mut Helper> {
        match self.kept.iter_mut().find(|kept| kept.track == track).map(|kept| &mut kept.helping) {
            Some(Helping::Running { helper, .. }) => Ok(helper),
            _ => Err(no_window_for(track)),
        }
    }

    pub fn open_window(&mut self, track: TrackId, title: &str) -> io::Result<()> {
        let opening = Request::OpenWindow { title: title.to_string() };
        asked_within(self.running(track)?, &opening, A_WINDOW_OPENS_WITHIN, |reply| matches!(reply, Reply::WindowOpened).then_some(()))
    }

    pub fn state_of(&mut self, track: TrackId) -> io::Result<Vec<u8>> {
        asked(self.running(track)?, &Request::GetState, |reply| match reply {
            Reply::State { state } => Some(state.clone()),
            _ => None,
        })
    }

    pub fn open_effect_window(&mut self, track: TrackId, place: usize, title: &str) -> io::Result<()> {
        self.effects.open_window(track, place, title)
    }

    pub fn window_edits(&mut self) -> Vec<Command> {
        let mut edits = Vec::new();
        for kept in &mut self.kept {
            let Helping::Running { helper, reported, reported_changed } = &mut kept.helping else { continue };
            for edited in helper.edits() {
                *reported_changed |= (edited.latency_frames, edited.tail_frames) != *reported;
                kept.plugin.state = edited.state;
                edits.push(Command::SetTrackInstrument { track: kept.track, instrument: Some(kept.plugin.clone()) });
            }
        }
        edits.extend(self.effects.window_edits());
        edits
    }

    pub fn window_keys(&mut self) -> Vec<Pressed> {
        let mut keys: Vec<Pressed> = self.running_helpers().flat_map(Helper::keys).collect();
        keys.extend(self.effects.window_keys());
        keys
    }

    fn running_helpers(&mut self) -> impl Iterator<Item = &mut Helper> {
        self.kept.iter_mut().filter_map(|kept| match &mut kept.helping {
            Helping::Running { helper, .. } => Some(helper),
            Helping::NotStarted(_) => None,
        })
    }

    pub fn settle(&mut self) -> Vec<Command> {
        for kept in &mut self.kept {
            if let Helping::Running { helper, .. } = &mut kept.helping {
                let _a_helper_gone_or_busy_is_skipped = helper.answer_within(&Request::Settle, A_HELPER_SETTLES_WITHIN);
            }
        }
        self.effects.settle();
        self.window_edits()
    }

    pub fn stop(&mut self, track: TrackId, engine: &mut EngineHandle) {
        engine.play_built_in(track);
        self.kept.retain(|kept| kept.track != track);
    }

    fn not_started(&self) -> impl Iterator<Item = &Kept> {
        self.kept.iter().filter(|kept| matches!(kept.helping, Helping::NotStarted(_)))
    }

    pub fn missing(&self) -> Vec<TrackId> {
        self.not_started().map(|kept| kept.track).collect()
    }

    pub fn missing_effects(&self) -> Vec<(TrackId, usize)> {
        self.effects.missing()
    }

    pub fn start_found(&mut self, project: &Project, found: &[Found], engine: &mut EngineHandle) {
        let missing: Vec<(TrackId, &PluginRef)> = self.not_started().map(|kept| (kept.track, &kept.plugin)).collect();
        let starting = self.start.starting();
        for track in now_found(&missing, found) {
            let _told_of_through_newly_stopped = self.play_starting(project, track, engine, starting);
        }
        self.effects.start_found(project, found, engine, starting);
    }

    pub fn newly_stopped(&mut self, project: &Project, found: &[Found]) -> Vec<PluginNotice> {
        let mut notices = Vec::new();
        for kept in self.kept.iter_mut().filter(|kept| !kept.told) {
            let words = match &mut kept.helping {
                Helping::Running { helper, .. } => {
                    if !helper.has_stopped() {
                        continue;
                    }
                    track_of(project, kept.track).and_then(named_from(found)).map(|(plugin, track)| stopped_notice(plugin, track))
                }
                Helping::NotStarted(why) => track_of(project, kept.track).and_then(named_from(found)).map(|(plugin, track)| not_started_notice(plugin, track, why)),
            };
            kept.told = true;
            notices.extend(words.map(|words| PluginNotice { track: kept.track, words }));
        }
        notices.extend(self.effects.newly_stopped(project, found));
        notices
    }
}

#[cfg(test)]
mod tests {
    use saw_core::{PluginRef, Project, Sound, TimeSignature, Track, TrackId};

    use super::{HelperChanges, helper_changes, not_started_notice, stopped_notice};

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
    fn the_notice_names_the_plugin_that_stopped_and_its_track() {
        assert_eq!(
            stopped_notice("fake:tone", &strings(Some(tone()))),
            "The plugin “fake:tone” on “Strings” stopped, so that track is silent. Restart it to hear it again."
        );
    }

    #[test]
    fn the_notice_of_a_plugin_that_could_not_start_says_why_that_its_track_is_silent_and_its_settings_are_kept() {
        assert_eq!(
            not_started_notice("fake:tone", &strings(Some(tone())), "no such plugin"),
            "The plugin “fake:tone” on “Strings” is missing or could not start (no such plugin), so that track is silent. Its settings are kept for when it can start. Restart it to try again."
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
}
