use std::io;
use std::path::{Path, PathBuf};

use saw_core::{PluginRef, Project, Track, TrackId};
use saw_engine::{EngineHandle, Instrument, NoteEvent, Stereo};
use saw_plugin_host::link::{Asker, Helper, MOST_FRAMES};
use saw_plugin_host::{Deadline, NoteAt, Reply, Request};

pub struct InAHelper {
    asker: Asker,
    deadline: Deadline,
    sample_rate: u32,
    latency_frames: u32,
    tail_frames: u32,
}

fn at_the_runs_start(event: NoteEvent) -> NoteAt {
    let event = match event {
        NoteEvent::On { pitch, velocity } => saw_plugin_host::NoteEvent::On { pitch, velocity },
        NoteEvent::Off { pitch } => saw_plugin_host::NoteEvent::Off { pitch },
    };
    NoteAt { frame: 0, event }
}

fn unexpected(reply: Reply) -> io::Error {
    let words = match reply {
        Reply::Refused { reason } => reason,
        other => format!("the helper answered {other:?}"),
    };
    io::Error::other(words)
}

fn asked<T>(helper: &mut Helper, request: &Request, wanted: impl FnOnce(&Reply) -> Option<T>) -> io::Result<T> {
    let reply = helper.answer(request)?;
    wanted(&reply).ok_or_else(|| unexpected(reply))
}

pub fn started_in_a_helper(program: &Path, id: &str, sample_rate: u32, deadline: Deadline) -> io::Result<(Helper, InAHelper)> {
    started_with_state(program, &PluginRef { id: id.to_string(), state: Vec::new() }, sample_rate, deadline)
}

fn started_with_state(program: &Path, plugin: &PluginRef, sample_rate: u32, deadline: Deadline) -> io::Result<(Helper, InAHelper)> {
    let (mut helper, asker) = Helper::start(program, sample_rate)?;
    asked(&mut helper, &Request::Load { id: plugin.id.clone() }, |reply| matches!(reply, Reply::Loaded).then_some(()))?;
    if !plugin.state.is_empty() {
        asked(&mut helper, &Request::SetState { state: plugin.state.clone() }, |reply| matches!(reply, Reply::StateSet).then_some(()))?;
    }
    let (latency_frames, tail_frames) = asked(&mut helper, &Request::Report, |reply| match reply {
        Reply::Report { latency_frames, tail_frames } => Some((*latency_frames, *tail_frames)),
        _ => None,
    })?;
    Ok((helper, InAHelper { asker, deadline, sample_rate, latency_frames, tail_frames }))
}

impl Instrument for InAHelper {
    fn hear(&mut self, event: NoteEvent) {
        self.asker.hear(at_the_runs_start(event));
    }

    fn process(&mut self, out: &mut [Stereo]) {
        for piece in out.chunks_mut(MOST_FRAMES) {
            let deadline = self.deadline.for_run(piece.len(), self.sample_rate);
            match self.asker.ask(piece.len(), deadline) {
                Some(answer) => piece.iter_mut().zip(answer.frames()).for_each(|(to, frame)| *to = Stereo { left: frame.left, right: frame.right }),
                None => piece.fill(Stereo::SILENCE),
            }
        }
    }

    fn reset(&mut self) {
        self.asker.reset();
    }

    fn latency_frames(&self) -> u32 {
        self.latency_frames
    }

    fn tail_frames(&self) -> u32 {
        self.tail_frames
    }
}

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
        let plugin = PluginRef { id: "au:aumu:dls :appl".to_string(), state: vec![1] };
        assert_eq!(
            stopped_notice(&strings(Some(plugin))).as_deref(),
            Some("The plugin “au:aumu:dls :appl” on “Strings” stopped, so that track is silent. Restart it to hear it again.")
        );
    }

    #[test]
    fn a_track_with_no_plugin_has_no_notice() {
        assert_eq!(stopped_notice(&strings(None)), None);
    }
}
