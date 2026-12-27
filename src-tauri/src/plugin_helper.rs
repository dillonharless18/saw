use std::io;
use std::path::Path;
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use saw_core::PluginRef;
use saw_engine::{Effect, Instrument, Knobs, NoteEvent, Stereo, Transport, this_callback_so_far};
use saw_plugin_host::link::{Answer, Asker, Helper, MOST_FRAMES};
use saw_plugin_host::host_time::{self, Meter, Span};
use saw_plugin_host::{Deadline, Frame, InACallback, NoteAt, Reply, Request, TurnAt};

use crate::plugin_knob_turns::{KnobScales, KnobsTurned, StateWantedBack};

struct Asking {
    asker: Asker,
    asked_ahead: Option<usize>,
    deadline: Deadline,
    sample_rate: u32,
}

pub struct EffectInAHelper {
    asking: Asking,
    latency_frames: u32,
    knobs: KnobsTurned,
    in_the_engine: Arc<()>,
}

#[derive(Default)]
pub struct HeldByTheEngine(Weak<()>);

impl HeldByTheEngine {
    pub fn is_let_go(&self) -> bool {
        self.0.strong_count() == 0
    }
}

pub struct InAHelper {
    asking: Asking,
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
    pub fn for_a_restart(self) -> StartsWithin {
        StartsWithin { a_plugin: self.all_at_once, ..self }
    }

    pub fn from_now(self) -> Starting {
        Starting { all_by: Instant::now() + self.all_at_once, a_plugin: self.a_plugin }
    }
}

impl Starting {
    pub fn a_plugin_by(self) -> Instant {
        self.all_by.min(Instant::now() + self.a_plugin)
    }
}

pub fn at_its_frame(at: usize, event: NoteEvent) -> NoteAt {
    let event = match event {
        NoteEvent::On { pitch, velocity } => saw_plugin_host::NoteEvent::On { pitch, velocity },
        NoteEvent::Off { pitch } => saw_plugin_host::NoteEvent::Off { pitch },
        NoteEvent::Control { controller, value } => saw_plugin_host::NoteEvent::Control { controller, value },
    };
    NoteAt { frame: u32::try_from(at).unwrap_or(u32::MAX), event }
}

pub fn at_its_frame_turned(at: usize, control: u32, value: f32) -> TurnAt {
    TurnAt { frame: u32::try_from(at).unwrap_or(u32::MAX), control, value }
}

pub fn as_the_plugin_is_told(now: Transport) -> host_time::Transport {
    host_time::Transport {
        playing: now.playing,
        sample: now.frame,
        tempo: now.tempo_bpm,
        meter: Meter { beats_a_bar: u32::from(now.meter.numerator), note_value: u32::from(now.meter.denominator) },
        cycle: now.looped.map(|looped| Span { start: looped.start, end: looped.end }),
    }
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
    Ok((helper, InAHelper { asking: Asking::new(asker, deadline, sample_rate), latency_frames, tail_frames }))
}

pub(crate) fn effect_started_with_state(program: &Path, plugin: &PluginRef, sample_rate: u32, deadline: Deadline, by: Instant) -> io::Result<(Helper, EffectInAHelper)> {
    let (mut helper, asker, (latency_frames, _tail_frames)) = loaded_with_state(program, plugin, sample_rate, by)?;
    let knobs = KnobsTurned::new(knob_scales_asked(&mut helper, by));
    Ok((helper, EffectInAHelper { asking: Asking::new(asker, deadline, sample_rate), latency_frames, knobs, in_the_engine: Arc::new(()) }))
}

fn knob_scales_asked(helper: &mut Helper, by: Instant) -> KnobScales {
    let knobs = asked_by(helper, &Request::Controls, by, |reply| match reply {
        Reply::Controls { controls } => Some(KnobScales::of(controls)),
        _ => None,
    });
    knobs.unwrap_or_default()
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

fn time_left(deadline: Deadline, frames: usize, sample_rate: u32) -> Option<Duration> {
    let callback = this_callback_so_far().map(|so_far| InACallback { frames: so_far.frames, elapsed: so_far.elapsed });
    deadline.left_for_a_run(frames, sample_rate, callback)
}

fn heard_into(piece: &mut [Stereo], answer: Option<Answer<'_>>) {
    match answer {
        Some(answer) => piece.iter_mut().zip(answer.frames()).for_each(|(to, frame)| *to = Stereo { left: frame.left, right: frame.right }),
        None => piece.fill(Stereo::SILENCE),
    }
}

impl Asking {
    fn new(asker: Asker, deadline: Deadline, sample_rate: u32) -> Asking {
        Asking { asker, asked_ahead: None, deadline, sample_rate }
    }

    fn heard_into(&mut self, out: &mut [Stereo], in_turn: AskedInTurn) {
        let asked_ahead = self.asked_ahead.take();
        heard_as_asked_ahead_or_in_turn(&mut self.asker, asked_ahead, out, (self.deadline, self.sample_rate), in_turn);
    }

    fn reset(&mut self) {
        self.asked_ahead = None;
        self.asker.reset();
    }

    fn told(&mut self, now: Transport) {
        self.asker.told(as_the_plugin_is_told(now));
    }

    fn turn(&mut self, at: usize, control: u32, value: f32) {
        self.asker.turn(at_its_frame_turned(at, control, value));
    }
}

impl InAHelper {
    pub fn tail_frames(&self) -> u32 {
        self.tail_frames
    }

    pub fn turn(&mut self, at: usize, control: u32, value: f32) {
        self.asking.turn(at, control, value);
    }
}

impl EffectInAHelper {
    pub fn turn(&mut self, at: usize, control: u32, value: f32) {
        self.asking.turn(at, control, value);
    }

    pub fn state_wanted_back(&self) -> StateWantedBack {
        self.knobs.state_wanted_back()
    }

    pub fn held_by_the_engine(&self) -> HeldByTheEngine {
        HeldByTheEngine(Arc::downgrade(&self.in_the_engine))
    }
}

impl Instrument for InAHelper {
    fn hear(&mut self, at: usize, event: NoteEvent) {
        self.asking.asker.hear(at_its_frame(at, event));
    }

    fn told(&mut self, now: Transport) {
        self.asking.told(now);
    }

    fn will_process(&mut self, frames: usize) {
        self.asking.asked_ahead = if frames <= MOST_FRAMES { self.asking.asker.ask_ahead(frames) } else { None };
    }

    fn process(&mut self, out: &mut [Stereo]) {
        self.asking.heard_into(out, asked_for_notes);
    }

    fn reset(&mut self) {
        self.asking.reset();
    }

    fn latency_frames(&self) -> u32 {
        self.latency_frames
    }
}

fn as_frames(audio: &[Stereo]) -> impl Iterator<Item = Frame> + '_ {
    audio.iter().map(|frame| Frame { left: frame.left, right: frame.right })
}

type AskedInTurn = for<'a> fn(&'a mut Asker, &[Stereo], Duration) -> Option<Answer<'a>>;

fn asked_for_notes<'a>(asker: &'a mut Asker, piece: &[Stereo], deadline: Duration) -> Option<Answer<'a>> {
    asker.ask(piece.len(), deadline)
}

fn asked_through<'a>(asker: &'a mut Asker, piece: &[Stereo], deadline: Duration) -> Option<Answer<'a>> {
    asker.ask_through(as_frames(piece), deadline)
}

fn heard_as_asked_ahead_or_in_turn(asker: &mut Asker, asked_ahead: Option<usize>, out: &mut [Stereo], (deadline, sample_rate): (Deadline, u32), in_turn: AskedInTurn) {
    if asked_ahead == Some(out.len()) {
        let left = time_left(deadline, out.len(), sample_rate).unwrap_or(Duration::ZERO);
        heard_into(out, asker.answer_asked_ahead(out.len(), left));
        return;
    }
    for piece in out.chunks_mut(MOST_FRAMES) {
        let left = time_left(deadline, piece.len(), sample_rate);
        let answer = left.and_then(|deadline| in_turn(asker, piece, deadline));
        heard_into(piece, answer);
    }
}

impl Effect for EffectInAHelper {
    fn told(&mut self, now: Transport) {
        self.asking.told(now);
    }

    fn will_process_following(&mut self, audio: &[Stereo], knobs: Knobs<'_>) {
        let asking = &mut self.asking;
        self.knobs.turned_through(knobs, audio.len(), |at, control, value| asking.turn(at, control, value));
        self.will_process(audio);
    }

    fn will_process(&mut self, audio: &[Stereo]) {
        let asking = &mut self.asking;
        let fits = audio.len() <= MOST_FRAMES && time_left(asking.deadline, audio.len(), asking.sample_rate).is_some();
        asking.asked_ahead = if fits { asking.asker.ask_through_ahead(as_frames(audio)) } else { None };
    }

    fn process(&mut self, audio: &mut [Stereo]) {
        self.asking.heard_into(audio, asked_through);
    }

    fn reset(&mut self) {
        self.asking.reset();
    }

    fn latency_frames(&self) -> u32 {
        self.latency_frames
    }
}
