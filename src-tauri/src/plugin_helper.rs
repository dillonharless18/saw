use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

use saw_core::PluginRef;
use saw_engine::{Effect, Instrument, NoteEvent, Stereo};
use saw_plugin_host::link::{Asker, Helper, MOST_FRAMES};
use saw_plugin_host::{Deadline, Frame, NoteAt, Reply, Request};

pub struct EffectInAHelper {
    asker: Asker,
    deadline: Deadline,
    sample_rate: u32,
    latency_frames: u32,
}

pub struct InAHelper {
    asker: Asker,
    deadline: Deadline,
    sample_rate: u32,
    latency_frames: u32,
    tail_frames: u32,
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

impl StartsWithin {
    pub fn from_now(self) -> Starting {
        Starting { all_by: Instant::now() + self.all_at_once, a_plugin: self.a_plugin }
    }
}

impl Starting {
    pub fn a_plugin_by(self) -> Instant {
        self.all_by.min(Instant::now() + self.a_plugin)
    }
}

pub fn at_the_runs_start(event: NoteEvent) -> NoteAt {
    let event = match event {
        NoteEvent::On { pitch, velocity } => saw_plugin_host::NoteEvent::On { pitch, velocity },
        NoteEvent::Off { pitch } => saw_plugin_host::NoteEvent::Off { pitch },
        NoteEvent::Control { controller, value } => saw_plugin_host::NoteEvent::Control { controller, value },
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

pub(crate) fn asked<T>(helper: &mut Helper, request: &Request, wanted: impl FnOnce(&Reply) -> Option<T>) -> io::Result<T> {
    let reply = helper.answer(request)?;
    wanted(&reply).ok_or_else(|| unexpected(reply))
}

pub(crate) fn asked_by<T>(helper: &mut Helper, request: &Request, by: Instant, wanted: impl FnOnce(&Reply) -> Option<T>) -> io::Result<T> {
    let reply = helper.answer_by(request, by)?;
    wanted(&reply).ok_or_else(|| unexpected(reply))
}

pub(crate) fn asked_within<T>(helper: &mut Helper, request: &Request, within: Duration, wanted: impl FnOnce(&Reply) -> Option<T>) -> io::Result<T> {
    let reply = helper.answer_within(request, within)?;
    wanted(&reply).ok_or_else(|| unexpected(reply))
}

pub fn started_in_a_helper(program: &Path, id: &str, sample_rate: u32, deadline: Deadline) -> io::Result<(Helper, InAHelper)> {
    started_with_state(program, &PluginRef { id: id.to_string(), state: Vec::new() }, sample_rate, deadline, Instant::now() + PLUGINS_START_WITHIN.a_plugin)
}

pub(crate) fn started_with_state(program: &Path, plugin: &PluginRef, sample_rate: u32, deadline: Deadline, by: Instant) -> io::Result<(Helper, InAHelper)> {
    let (helper, asker, (latency_frames, tail_frames)) = loaded_with_state(program, plugin, sample_rate, by)?;
    Ok((helper, InAHelper { asker, deadline, sample_rate, latency_frames, tail_frames }))
}

pub(crate) fn effect_started_with_state(program: &Path, plugin: &PluginRef, sample_rate: u32, deadline: Deadline, by: Instant) -> io::Result<(Helper, EffectInAHelper)> {
    let (helper, asker, (latency_frames, _tail_frames)) = loaded_with_state(program, plugin, sample_rate, by)?;
    Ok((helper, EffectInAHelper { asker, deadline, sample_rate, latency_frames }))
}

fn no_time_left_to_start() -> io::Error {
    io::Error::new(io::ErrorKind::TimedOut, "there was no time left to start it")
}

fn loaded_with_state(program: &Path, plugin: &PluginRef, sample_rate: u32, by: Instant) -> io::Result<(Helper, Asker, (u32, u32))> {
    if Instant::now() >= by {
        return Err(no_time_left_to_start());
    }
    let (mut helper, asker) = Helper::start(program, sample_rate)?;
    asked_by(&mut helper, &Request::Load { id: plugin.id.clone() }, by, |reply| matches!(reply, Reply::Loaded).then_some(()))?;
    if !plugin.state.is_empty() {
        asked_by(&mut helper, &Request::SetState { state: plugin.state.clone() }, by, |reply| matches!(reply, Reply::StateSet).then_some(()))?;
    }
    let (latency_frames, tail_frames) = asked_by(&mut helper, &Request::Report, by, |reply| match reply {
        Reply::Report { latency_frames, tail_frames } => Some((*latency_frames, *tail_frames)),
        _ => None,
    })?;
    Ok((helper, asker, (latency_frames, tail_frames)))
}

impl InAHelper {
    pub fn tail_frames(&self) -> u32 {
        self.tail_frames
    }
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
}

impl Effect for EffectInAHelper {
    fn process(&mut self, audio: &mut [Stereo]) {
        for piece in audio.chunks_mut(MOST_FRAMES) {
            let deadline = self.deadline.for_run(piece.len(), self.sample_rate);
            let audio_in = piece.iter().map(|frame| Frame { left: frame.left, right: frame.right });
            match self.asker.ask_through(audio_in, deadline) {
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
}
