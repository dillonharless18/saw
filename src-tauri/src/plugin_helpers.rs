use std::io;
use std::path::PathBuf;

use saw_core::{PluginRef, Project, Track, TrackId};
use saw_engine::EngineHandle;
use saw_plugin_host::Deadline;
use saw_plugin_host::link::Helper;

use crate::plugin_helper::{InAHelper, started_with_state};

pub fn stopped_notice(track: &Track) -> Option<String> {
    let plugin = track.instrument.as_ref()?;
    Some(format!("The plugin “{}” on “{}” stopped, so that track is silent. Restart it to hear it again.", plugin.id, track.name))
}

pub fn not_started_notice(track: &Track, why: &str) -> Option<String> {
    let plugin = track.instrument.as_ref()?;
    Some(format!("The plugin “{}” on “{}” could not start ({why}), so that track plays its own sound. Restart it to try again.", plugin.id, track.name))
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
}

pub fn helper_changes(kept: &[(TrackId, &PluginRef)], wanted: &[(TrackId, &PluginRef)]) -> HelperChanges {
    let missing_from = |list: &[(TrackId, &PluginRef)], (track, plugin): &(TrackId, &PluginRef)| !list.iter().any(|(t, p)| t == track && p == plugin);
    HelperChanges {
        stop: kept.iter().filter(|pair| missing_from(wanted, pair)).map(|(track, _)| *track).collect(),
        start: wanted.iter().filter(|pair| missing_from(kept, pair)).map(|(track, _)| *track).collect(),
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
}

impl HelperStart {
    pub fn started(&self, plugin: &PluginRef) -> io::Result<(Helper, InAHelper)> {
        started_with_state(&self.program, plugin, self.sample_rate, self.deadline)
    }
}

enum Helping {
    Running(Helper),
    NotStarted(String),
}

struct Kept {
    track: TrackId,
    plugin: PluginRef,
    helping: Helping,
    told: bool,
}

pub struct PluginHelpers {
    start: HelperStart,
    kept: Vec<Kept>,
}

fn the_track(project: &Project, track: TrackId) -> Option<&Track> {
    project.tracks().iter().find(|t| t.id == track)
}

pub fn plugin_of(project: &Project, track: TrackId) -> Option<&PluginRef> {
    the_track(project, track).and_then(|t| t.instrument.as_ref())
}

fn no_plugin_on(track: TrackId) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, format!("track {} plays no plugin", track.0))
}

impl PluginHelpers {
    pub fn new(start: HelperStart) -> PluginHelpers {
        PluginHelpers { start, kept: Vec::new() }
    }

    pub fn play(&mut self, project: &Project, track: TrackId, engine: &mut EngineHandle) -> io::Result<()> {
        let plugin = plugin_of(project, track).ok_or_else(|| no_plugin_on(track))?;
        let started = self.start.started(plugin);
        self.kept.retain(|kept| kept.track != track);
        let (helping, outcome) = match started {
            Ok((helper, instrument)) => {
                engine.play_through(track, Box::new(instrument));
                (Helping::Running(helper), Ok(()))
            }
            Err(error) => {
                engine.play_built_in(track);
                (Helping::NotStarted(error.to_string()), Err(error))
            }
        };
        self.kept.push(Kept { track, plugin: plugin.clone(), helping, told: false });
        outcome
    }

    pub fn follow(&mut self, project: &Project, engine: &mut EngineHandle) {
        let kept: Vec<(TrackId, &PluginRef)> = self.kept.iter().map(|kept| (kept.track, &kept.plugin)).collect();
        let changes = helper_changes(&kept, &plugins_wanted(project));
        for track in changes.stop {
            self.stop(track, engine);
        }
        for track in changes.start {
            let _told_of_through_newly_stopped = self.play(project, track, engine);
        }
    }

    pub fn stop(&mut self, track: TrackId, engine: &mut EngineHandle) {
        engine.play_built_in(track);
        self.kept.retain(|kept| kept.track != track);
    }

    pub fn newly_stopped(&mut self, project: &Project) -> Vec<PluginNotice> {
        let mut notices = Vec::new();
        for kept in self.kept.iter_mut().filter(|kept| !kept.told) {
            let words = match &mut kept.helping {
                Helping::Running(helper) => match helper.has_stopped() {
                    true => the_track(project, kept.track).and_then(stopped_notice),
                    false => continue,
                },
                Helping::NotStarted(why) => the_track(project, kept.track).and_then(|track| not_started_notice(track, why)),
            };
            kept.told = true;
            notices.extend(words.map(|words| PluginNotice { track: kept.track, words }));
        }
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
            stopped_notice(&strings(Some(tone()))).as_deref(),
            Some("The plugin “fake:tone” on “Strings” stopped, so that track is silent. Restart it to hear it again.")
        );
    }

    #[test]
    fn the_notice_of_a_plugin_that_could_not_start_says_why_and_that_its_track_plays_its_own_sound() {
        assert_eq!(
            not_started_notice(&strings(Some(tone())), "no such plugin").as_deref(),
            Some("The plugin “fake:tone” on “Strings” could not start (no such plugin), so that track plays its own sound. Restart it to try again.")
        );
    }

    #[test]
    fn a_track_with_no_plugin_has_no_notice() {
        assert_eq!(stopped_notice(&strings(None)), None);
        assert_eq!(not_started_notice(&strings(None), "why"), None);
    }

    #[test]
    fn a_plugin_wanted_and_kept_alike_changes_nothing() {
        let (tone, track) = (tone(), TrackId(3));
        assert_eq!(helper_changes(&[(track, &tone)], &[(track, &tone)]), HelperChanges::default());
    }

    #[test]
    fn a_plugin_newly_wanted_is_started_and_one_no_longer_wanted_is_stopped() {
        let tone = tone();
        assert_eq!(helper_changes(&[(TrackId(1), &tone)], &[(TrackId(2), &tone)]), HelperChanges { stop: vec![TrackId(1)], start: vec![TrackId(2)] });
    }

    #[test]
    fn a_track_whose_plugin_or_its_state_changes_is_stopped_and_started_again() {
        let (tone, louder) = (tone(), PluginRef { state: vec![2], ..tone() });
        let choir = PluginRef { id: "fake:choir".to_string(), ..tone.clone() };
        assert_eq!(helper_changes(&[(TrackId(1), &tone)], &[(TrackId(1), &louder)]), HelperChanges { stop: vec![TrackId(1)], start: vec![TrackId(1)] });
        assert_eq!(helper_changes(&[(TrackId(1), &tone)], &[(TrackId(1), &choir)]), HelperChanges { stop: vec![TrackId(1)], start: vec![TrackId(1)] });
    }
}
