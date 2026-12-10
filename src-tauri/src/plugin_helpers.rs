use std::io;
use std::path::PathBuf;

use saw_core::{Project, Track, TrackId};
use saw_engine::EngineHandle;
use saw_plugin_host::Deadline;
use saw_plugin_host::link::Helper;

use crate::plugin_helper::started_with_state;

pub fn stopped_notice(track: &Track) -> Option<String> {
    let plugin = track.instrument.as_ref()?;
    Some(format!("The plugin “{}” on “{}” stopped, so that track is silent. Restart it to hear it again.", plugin.id, track.name))
}

pub struct HelperStart {
    pub program: PathBuf,
    pub sample_rate: u32,
    pub deadline: Deadline,
}

struct Running {
    track: TrackId,
    helper: Helper,
    told: bool,
}

pub struct PluginHelpers {
    start: HelperStart,
    running: Vec<Running>,
}

fn the_track(project: &Project, track: TrackId) -> Option<&Track> {
    project.tracks().iter().find(|t| t.id == track)
}

fn no_plugin_on(track: TrackId) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, format!("track {} plays no plugin", track.0))
}

impl PluginHelpers {
    pub fn new(start: HelperStart) -> PluginHelpers {
        PluginHelpers { start, running: Vec::new() }
    }

    pub fn play(&mut self, project: &Project, track: TrackId, engine: &mut EngineHandle) -> io::Result<()> {
        let plugin = the_track(project, track).and_then(|t| t.instrument.as_ref()).ok_or_else(|| no_plugin_on(track))?;
        let (helper, instrument) = started_with_state(&self.start.program, plugin, self.start.sample_rate, self.start.deadline)?;
        engine.play_through(track, Box::new(instrument));
        self.running.retain(|running| running.track != track);
        self.running.push(Running { track, helper, told: false });
        Ok(())
    }

    pub fn newly_stopped(&mut self, project: &Project) -> Vec<String> {
        let mut notices = Vec::new();
        for running in self.running.iter_mut().filter(|running| !running.told) {
            if running.helper.has_stopped() {
                running.told = true;
                notices.extend(the_track(project, running.track).and_then(stopped_notice));
            }
        }
        notices
    }
}

#[cfg(test)]
mod tests {
    use saw_core::{PluginRef, Project, Sound, TimeSignature, Track};

    use super::stopped_notice;

    fn strings(instrument: Option<PluginRef>) -> Track {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let id = project.add_track_playing("Strings", Sound::Synth);
        let mut track = project.tracks().iter().find(|t| t.id == id).cloned().expect("the track just added");
        track.instrument = instrument;
        track
    }

    #[test]
    fn the_notice_names_the_plugin_that_stopped_and_its_track() {
        let plugin = PluginRef { id: "fake:tone".to_string(), state: vec![1] };
        assert_eq!(
            stopped_notice(&strings(Some(plugin))).as_deref(),
            Some("The plugin “fake:tone” on “Strings” stopped, so that track is silent. Restart it to hear it again.")
        );
    }

    #[test]
    fn a_track_with_no_plugin_has_no_notice() {
        assert_eq!(stopped_notice(&strings(None)), None);
    }
}
