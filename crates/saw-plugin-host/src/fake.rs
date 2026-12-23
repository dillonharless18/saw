use std::f32::consts::TAU;
use std::io::{self, Write};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::host::Format;
use crate::host_time::Transport;
use crate::keys::{KeyDown, Pressed, SPACE_KEY_CODE, sent_to_saw};
use crate::plugin::{Alongside, Frame, NoteAt, NoteEvent, Parameter, Plugin, Preset, Probed, Refused, Setup, preset_numbered};
use crate::steps::Edit;
use crate::fake_swept::{Hand, Swept};

pub const FORMAT: Format = Format {
    prefix: "fake",
    load,
    pump,
};

const TONE: &str = "tone";
const LATE: &str = "late";
const FRAGILE: &str = "fragile";
const DELAYED: &str = "delayed";
const KNOB: &str = "knob";
const STUCK: &str = "stuck";
const QUIETER: &str = "quieter";
const NEEDS_AN_APP: &str = "needs-an-app";
const QUIETER_AT_FIRST: f32 = 0.5;
const BRITTLE: &str = "brittle";
const LAGGING: &str = "lagging";
const CHATTY: &str = "chatty";
const SOUNDS: &str = "sounds";
const TYPIST: &str = "typist";
const PROGRAMS: &str = "programs";
const HEAVY: &str = "heavy";
const CONTROLS: &str = "controls";
const KEEPS_TIME: &str = "keeps-time";
const SLOW: &str = "slow";
const SLOW_THROUGH: &str = "slow-through";
const TOLD_TIME: &str = "told-time";
const FORGETFUL: &str = "forgetful";
const FORGETFUL_TOLD: &str = "forgetful-told";
const NEVER_HOLDS: &str = "never-holds";
const SLOW_TO_TAKE: &str = "slow-to-take";
const SWEPT: &str = "swept";
const SWEPT_UNTOLD_HAND: &str = "swept-untold-hand";
const SWEPT_TOLD_HAND: &str = "swept-told-hand";
pub const FORGOTTEN: &[u8] = b"a new project";
pub const SLOW_RENDER_SHARE_OF_A_RUN: f64 = 0.4;
const LEVEL_CONTROL: u32 = 0;
const UNNAMED_CONTROL: u32 = 1;
const METER_CONTROL: u32 = 2;
pub const HEAVY_WINDOW_TAKES: Duration = Duration::from_millis(300);
pub const HEAVY_STATE_TAKES: Duration = Duration::from_millis(300);
pub const HEAVY_STATE_BYTES: usize = 1 << 20;
const LEVEL_BYTES: usize = 4;
const PROGRAMS_LISTED: [(&str, f32); 3] = [("Rhodes", FULL_LEVEL), ("Wurli", 0.5), ("Clav", 0.25)];
const PROGRAM_PARAMETER: u32 = 0;
const S_KEY_CODE: u16 = 1;
const K_KEY_CODE: u16 = 40;
const SOUNDS_LISTED: [(&str, f32); 3] = [("Full", FULL_LEVEL), ("Soft", 0.5), ("Whisper", 0.125)];
pub const CHATTY_SAYS_AS_IT_LOADS: &str = "initializing the chatty fake";
pub const CHATTY_SAYS_AS_IT_RENDERS: &str = "the chatty fake rendered a block";
pub const LAGGING_AT_FIRST_FRAMES: u32 = 96;
const LAGGING_AT_MOST_FRAMES: usize = 4_096;
pub const BRITTLE_BREAKS_ON_RUN: usize = 40;
pub const STUCK_WINDOW_TAKES: Duration = Duration::from_secs(3);
const A_TURN_OF_THE_KNOB: f32 = 0.5;
pub const DELAYED_BY_FRAMES: usize = 96;
const THE_BREAKING_PITCH: u8 = 0;
pub const LATE_FIRST_RENDER_TAKES: Duration = Duration::from_millis(500);
const PITCHES: usize = 128;
const A4_HZ: f32 = 440.0;
const A4_PITCH: f32 = 69.0;
const SEMITONES_AN_OCTAVE: f32 = 12.0;
const LOUDEST_SINE: f32 = 0.25;
const MOST_VELOCITY: f32 = 127.0;
const FULL_LEVEL: f32 = 1.0;
const CHANNEL_VOLUME: u8 = 7;
const MOST_CONTROL_VALUE: f32 = 127.0;

fn load(name: &str, setup: Setup) -> Result<Box<dyn Plugin>, Refused> {
    match name {
        TONE => Ok(Box::new(Tone::new(setup))),
        LATE => Ok(Box::new(Late { tone: Tone::new(setup), waited: false })),
        FRAGILE => Ok(Box::new(Fragile { tone: Tone::new(setup) })),
        DELAYED => Ok(Box::new(Delayed { tone: Tone::new(setup), line: [Frame::SILENCE; DELAYED_BY_FRAMES], next: 0 })),
        KNOB => Ok(Box::new(Knob { tone: Tone::new(setup), edits: Vec::new() })),
        STUCK => Ok(Box::new(Stuck { tone: Tone::new(setup) })),
        QUIETER => Ok(Box::new(Quieter { level: QUIETER_AT_FIRST })),
        NEEDS_AN_APP => needing_an_app(setup),
        BRITTLE => Ok(Box::new(Brittle { quieter: Quieter { level: QUIETER_AT_FIRST }, runs: 0 })),
        LAGGING => Ok(Box::new(Lagging::by(LAGGING_AT_FIRST_FRAMES as usize))),
        CHATTY => Ok(Box::new(Chatty::loaded(setup))),
        TYPIST => Ok(Box::new(Typist { tone: Tone::new(setup) })),
        SOUNDS | PROGRAMS | CONTROLS => probed(name, setup).map(|plugin| -> Box<dyn Plugin> { plugin }),
        HEAVY => Ok(Box::new(Heavy::new(setup))),
        KEEPS_TIME => Ok(Box::new(KeepsTime { tone: Tone::new(setup) })),
        SLOW => Ok(Box::new(Slow { tone: Tone::new(setup), sample_rate: setup.sample_rate })),
        SLOW_THROUGH => Ok(Box::new(SlowThrough { sample_rate: setup.sample_rate })),
        TOLD_TIME => Ok(Box::new(ToldTime { now: Transport::STOPPED })),
        FORGETFUL => Ok(Box::new(Forgetful::new(Forgets::Once, Says::Nothing))),
        FORGETFUL_TOLD => Ok(Box::new(Forgetful::new(Forgets::Once, Says::Replaced))),
        NEVER_HOLDS => Ok(Box::new(Forgetful::new(Forgets::Always, Says::Nothing))),
        SLOW_TO_TAKE => Ok(Box::new(Forgetful::new(Forgets::Never, Says::Nothing))),
        SWEPT => Ok(Box::new(Swept::new(Hand::Away))),
        SWEPT_UNTOLD_HAND => Ok(Box::new(Swept::new(Hand::TurnsLevelUntold))),
        SWEPT_TOLD_HAND => Ok(Box::new(Swept::new(Hand::TurnsLevelTold))),
        _ => Err(Refused(format!("the fake format has only {}, not {name:?}", quoted_and_joined(&NAMES)))),
    }
}

pub fn probed(name: &str, setup: Setup) -> Result<Box<dyn Probed>, Refused> {
    match name {
        SOUNDS => Ok(Box::new(Sounds { tone: Tone::new(setup), picked: 0, edits: Vec::new() })),
        PROGRAMS => Ok(Box::new(Programs { tone: Tone::new(setup), picked: 0 })),
        CONTROLS => Ok(Box::new(Controls { tone: Tone::new(setup), unnamed: 0.0, edits: Vec::new() })),
        _ => Err(Refused(format!("the fake format probes only {}, not {name:?}", quoted_and_joined(&PROBED)))),
    }
}

const PROBED: [&str; 3] = [SOUNDS, PROGRAMS, CONTROLS];

const NAMES: [&str; 27] = [
    TONE, LATE, FRAGILE, DELAYED, KNOB, STUCK, QUIETER, NEEDS_AN_APP, BRITTLE, LAGGING, CHATTY, SOUNDS, TYPIST, PROGRAMS, HEAVY, CONTROLS, KEEPS_TIME, SLOW, SLOW_THROUGH, TOLD_TIME, FORGETFUL, FORGETFUL_TOLD, NEVER_HOLDS,
    SLOW_TO_TAKE, SWEPT, SWEPT_UNTOLD_HAND, SWEPT_TOLD_HAND,
];

fn quoted_and_joined(names: &[&str]) -> String {
    let quoted: Vec<String> = names.iter().map(|name| format!("{name:?}")).collect();
    match quoted.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => String::new(),
    }
}

#[cfg(target_os = "macos")]
fn needing_an_app(setup: Setup) -> Result<Box<dyn Plugin>, Refused> {
    match crate::app::missing(&crate::app::seen()).as_slice() {
        [] => Ok(Box::new(Tone::new(setup))),
        missing => Err(Refused(format!("this plugin needs a host with {}", missing.join(" and ")))),
    }
}

#[cfg(not(target_os = "macos"))]
fn needing_an_app(_setup: Setup) -> Result<Box<dyn Plugin>, Refused> {
    Err(Refused("this plugin needs a Mac app as its host".to_string()))
}

#[derive(Clone, Copy)]
struct Sine {
    phase: f32,
    step: f32,
    gain: f32,
}

struct Tone {
    sines: [Option<Sine>; PITCHES],
    sample_rate: f32,
    level: f32,
}

fn level_from(state: &[u8]) -> Result<f32, Refused> {
    let bytes: [u8; 4] = state.try_into().map_err(|_| {
        Refused(format!(
            "a fake's level is 4 bytes, not {}",
            state.len()
        ))
    })?;
    let level = f32::from_le_bytes(bytes);
    if level.is_finite() && level >= 0.0 {
        Ok(level)
    } else {
        Err(Refused(format!("a fake's level cannot be {level}")))
    }
}

fn frame_within(note: &NoteAt, from: usize, frames: usize) -> usize {
    usize::try_from(note.frame)
        .unwrap_or(usize::MAX)
        .clamp(from, frames)
}

impl Tone {
    fn new(setup: Setup) -> Tone {
        Tone {
            sines: [None; PITCHES],
            sample_rate: setup.sample_rate as f32,
            level: FULL_LEVEL,
        }
    }

    fn sine_of(&self, pitch: u8, velocity: u8) -> Sine {
        let hz = A4_HZ * 2f32.powf((f32::from(pitch) - A4_PITCH) / SEMITONES_AN_OCTAVE);
        Sine {
            phase: 0.0,
            step: hz / self.sample_rate,
            gain: LOUDEST_SINE * f32::from(velocity) / MOST_VELOCITY,
        }
    }

    fn hear(&mut self, event: NoteEvent) {
        match event {
            NoteEvent::On { pitch, velocity } => self.hold(pitch, Some(self.sine_of(pitch, velocity))),
            NoteEvent::Off { pitch } => self.hold(pitch, None),
            NoteEvent::Control { controller: CHANNEL_VOLUME, value } => self.level = f32::from(value) / MOST_CONTROL_VALUE,
            NoteEvent::Control { .. } => {}
        }
    }

    fn hold(&mut self, pitch: u8, sine: Option<Sine>) {
        if let Some(held) = self.sines.get_mut(usize::from(pitch)) {
            *held = sine;
        }
    }

    fn play(&mut self, out: &mut [Frame]) {
        for frame in out {
            let mut sum = 0.0;
            for sine in self.sines.iter_mut().flatten() {
                sum += (sine.phase * TAU).sin() * sine.gain;
                sine.phase = (sine.phase + sine.step).fract();
            }
            *frame = Frame::centred(sum * self.level);
        }
    }
}

impl Plugin for Tone {
    fn render(&mut self, notes: &[NoteAt], out: &mut [Frame]) {
        let mut from = 0;
        for note in notes {
            let at = frame_within(note, from, out.len());
            self.play(&mut out[from..at]);
            self.hear(note.event);
            from = at;
        }
        self.play(&mut out[from..]);
    }

    fn state(&self) -> Result<Vec<u8>, Refused> {
        Ok(self.level.to_le_bytes().to_vec())
    }

    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused> {
        self.level = level_from(state)?;
        Ok(())
    }

    fn latency_frames(&self) -> u32 {
        0
    }

    fn tail_frames(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.sines = [None; PITCHES];
    }
}

struct Late {
    tone: Tone,
    waited: bool,
}

impl Plugin for Late {
    fn render(&mut self, notes: &[NoteAt], out: &mut [Frame]) {
        if !self.waited {
            thread::sleep(LATE_FIRST_RENDER_TAKES);
            self.waited = true;
        }
        self.tone.render(notes, out);
    }

    fn state(&self) -> Result<Vec<u8>, Refused> {
        self.tone.state()
    }

    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused> {
        self.tone.set_state(state)
    }

    fn latency_frames(&self) -> u32 {
        self.tone.latency_frames()
    }

    fn tail_frames(&self) -> u32 {
        self.tone.tail_frames()
    }

    fn reset(&mut self) {
        self.tone.reset();
    }
}

struct Fragile {
    tone: Tone,
}

fn breaks_on(note: &NoteAt) -> bool {
    matches!(note.event, NoteEvent::On { pitch: THE_BREAKING_PITCH, .. })
}

impl Plugin for Fragile {
    fn render(&mut self, notes: &[NoteAt], out: &mut [Frame]) {
        if notes.iter().any(breaks_on) {
            std::process::abort();
        }
        self.tone.render(notes, out);
    }

    fn state(&self) -> Result<Vec<u8>, Refused> {
        self.tone.state()
    }

    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused> {
        self.tone.set_state(state)
    }

    fn latency_frames(&self) -> u32 {
        self.tone.latency_frames()
    }

    fn tail_frames(&self) -> u32 {
        self.tone.tail_frames()
    }

    fn reset(&mut self) {
        self.tone.reset();
    }
}

struct Delayed {
    tone: Tone,
    line: [Frame; DELAYED_BY_FRAMES],
    next: usize,
}

impl Plugin for Delayed {
    fn render(&mut self, notes: &[NoteAt], out: &mut [Frame]) {
        self.tone.render(notes, out);
        for frame in out {
            *frame = std::mem::replace(&mut self.line[self.next], *frame);
            self.next = (self.next + 1) % DELAYED_BY_FRAMES;
        }
    }

    fn state(&self) -> Result<Vec<u8>, Refused> {
        self.tone.state()
    }

    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused> {
        self.tone.set_state(state)
    }

    fn latency_frames(&self) -> u32 {
        DELAYED_BY_FRAMES as u32
    }

    fn tail_frames(&self) -> u32 {
        self.tone.tail_frames()
    }

    fn reset(&mut self) {
        self.tone.reset();
        self.line = [Frame::SILENCE; DELAYED_BY_FRAMES];
    }
}

struct Knob {
    tone: Tone,
    edits: Vec<Edit>,
}

impl Plugin for Knob {
    fn render(&mut self, notes: &[NoteAt], out: &mut [Frame]) {
        self.tone.render(notes, out);
    }

    fn state(&self) -> Result<Vec<u8>, Refused> {
        self.tone.state()
    }

    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused> {
        self.tone.set_state(state)?;
        self.edits.push(Edit::Replaced);
        Ok(())
    }

    fn latency_frames(&self) -> u32 {
        self.tone.latency_frames()
    }

    fn tail_frames(&self) -> u32 {
        self.tone.tail_frames()
    }

    fn reset(&mut self) {
        self.tone.reset();
    }

    fn open_window(&mut self, _title: &str) -> Result<(), Refused> {
        self.tone.level *= A_TURN_OF_THE_KNOB;
        self.edits.extend([Edit::Began, Edit::Changed, Edit::Ended]);
        Ok(())
    }

    fn edits(&mut self) -> Vec<Edit> {
        std::mem::take(&mut self.edits)
    }
}

struct Heavy {
    tone: Tone,
    level: Arc<AtomicU32>,
    alongside: Option<HeavyAlongside>,
}

struct HeavyAlongside {
    level: Arc<AtomicU32>,
    edits: Vec<Edit>,
}

fn level_in(level: &AtomicU32) -> f32 {
    f32::from_bits(level.load(Ordering::Acquire))
}

fn heavy_state(level: f32) -> Vec<u8> {
    thread::sleep(HEAVY_STATE_TAKES);
    let mut state = vec![0; HEAVY_STATE_BYTES];
    state[..LEVEL_BYTES].copy_from_slice(&level.to_le_bytes());
    state
}

fn heavy_state_taken(level: &AtomicU32, state: &[u8]) -> Result<(), Refused> {
    thread::sleep(HEAVY_STATE_TAKES);
    let taken = level_from(state.get(..LEVEL_BYTES).unwrap_or(state))?;
    level.store(taken.to_bits(), Ordering::Release);
    Ok(())
}

impl Heavy {
    fn new(setup: Setup) -> Heavy {
        let level = Arc::new(AtomicU32::new(FULL_LEVEL.to_bits()));
        let alongside = HeavyAlongside { level: Arc::clone(&level), edits: Vec::new() };
        Heavy { tone: Tone::new(setup), level, alongside: Some(alongside) }
    }
}

impl Plugin for Heavy {
    fn render(&mut self, notes: &[NoteAt], out: &mut [Frame]) {
        self.tone.level = level_in(&self.level);
        self.tone.render(notes, out);
    }

    fn state(&self) -> Result<Vec<u8>, Refused> {
        Ok(heavy_state(level_in(&self.level)))
    }

    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused> {
        heavy_state_taken(&self.level, state)
    }

    fn latency_frames(&self) -> u32 {
        0
    }

    fn tail_frames(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.tone.reset();
    }

    fn alongside(&mut self) -> Option<Box<dyn Alongside>> {
        self.alongside.take().map(|alongside| Box::new(alongside) as Box<dyn Alongside>)
    }
}

impl Alongside for HeavyAlongside {
    fn state(&self) -> Result<Vec<u8>, Refused> {
        Ok(heavy_state(level_in(&self.level)))
    }

    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused> {
        heavy_state_taken(&self.level, state)
    }

    fn open_window(&mut self, _title: &str) -> Result<(), Refused> {
        thread::sleep(HEAVY_WINDOW_TAKES);
        let turned = level_in(&self.level) * A_TURN_OF_THE_KNOB;
        self.level.store(turned.to_bits(), Ordering::Release);
        self.edits.extend([Edit::Began, Edit::Changed, Edit::Ended]);
        Ok(())
    }

    fn edits(&mut self) -> Vec<Edit> {
        std::mem::take(&mut self.edits)
    }
}

struct Stuck {
    tone: Tone,
}

impl Plugin for Stuck {
    fn render(&mut self, notes: &[NoteAt], out: &mut [Frame]) {
        self.tone.render(notes, out);
    }

    fn state(&self) -> Result<Vec<u8>, Refused> {
        self.tone.state()
    }

    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused> {
        self.tone.set_state(state)
    }

    fn latency_frames(&self) -> u32 {
        self.tone.latency_frames()
    }

    fn tail_frames(&self) -> u32 {
        self.tone.tail_frames()
    }

    fn reset(&mut self) {
        self.tone.reset();
    }

    fn open_window(&mut self, _title: &str) -> Result<(), Refused> {
        thread::sleep(STUCK_WINDOW_TAKES);
        Ok(())
    }
}

struct KeepsTime {
    tone: Tone,
}

#[cfg(target_os = "macos")]
fn rendering_in_real_time() -> bool {
    crate::real_time::this_thread_is_kept_to_time()
}

#[cfg(not(target_os = "macos"))]
fn rendering_in_real_time() -> bool {
    false
}

impl Plugin for KeepsTime {
    fn render(&mut self, notes: &[NoteAt], out: &mut [Frame]) {
        self.tone.render(notes, out);
        if !rendering_in_real_time() {
            out.fill(Frame::SILENCE);
        }
    }

    fn state(&self) -> Result<Vec<u8>, Refused> {
        self.tone.state()
    }

    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused> {
        self.tone.set_state(state)
    }

    fn latency_frames(&self) -> u32 {
        self.tone.latency_frames()
    }

    fn tail_frames(&self) -> u32 {
        self.tone.tail_frames()
    }

    fn reset(&mut self) {
        self.tone.reset();
    }
}

struct Slow {
    tone: Tone,
    sample_rate: u32,
}

fn busy_for(how_long: Duration) {
    let started = Instant::now();
    while started.elapsed() < how_long {
        std::hint::spin_loop();
    }
}

fn busy_for_a_slow_share_of(frames: usize, sample_rate: u32) {
    busy_for(Duration::from_secs_f64(frames as f64 / f64::from(sample_rate) * SLOW_RENDER_SHARE_OF_A_RUN));
}

impl Plugin for Slow {
    fn render(&mut self, notes: &[NoteAt], out: &mut [Frame]) {
        busy_for_a_slow_share_of(out.len(), self.sample_rate);
        self.tone.render(notes, out);
    }

    fn state(&self) -> Result<Vec<u8>, Refused> {
        self.tone.state()
    }

    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused> {
        self.tone.set_state(state)
    }

    fn latency_frames(&self) -> u32 {
        self.tone.latency_frames()
    }

    fn tail_frames(&self) -> u32 {
        self.tone.tail_frames()
    }

    fn reset(&mut self) {
        self.tone.reset();
    }
}

struct SlowThrough {
    sample_rate: u32,
}

impl Plugin for SlowThrough {
    fn render(&mut self, _an_effect_takes_no_notes: &[NoteAt], audio: &mut [Frame]) {
        busy_for_a_slow_share_of(audio.len(), self.sample_rate);
    }

    fn state(&self) -> Result<Vec<u8>, Refused> {
        Ok(Vec::new())
    }

    fn set_state(&mut self, _state: &[u8]) -> Result<(), Refused> {
        Ok(())
    }

    fn latency_frames(&self) -> u32 {
        0
    }

    fn tail_frames(&self) -> u32 {
        0
    }

    fn reset(&mut self) {}
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Forgets {
    Once,
    Always,
    Never,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Says {
    Nothing,
    Replaced,
}

struct Forgetful {
    contents: Vec<u8>,
    at_its_next_poll: Option<Vec<u8>>,
    forgets: Forgets,
    says: Says,
    edits: Vec<Edit>,
}

impl Forgetful {
    fn new(forgets: Forgets, says: Says) -> Forgetful {
        Forgetful { contents: FORGOTTEN.to_vec(), at_its_next_poll: None, forgets, says, edits: Vec::new() }
    }

    fn forgets_now(&mut self) -> bool {
        match self.forgets {
            Forgets::Once => {
                self.forgets = Forgets::Never;
                true
            }
            Forgets::Always => true,
            Forgets::Never => false,
        }
    }

    fn polled(&mut self) {
        let Some(contents) = self.at_its_next_poll.take() else { return };
        self.contents = contents;
        if self.says == Says::Replaced {
            self.edits.push(Edit::Replaced);
        }
    }
}

impl Plugin for Forgetful {
    fn render(&mut self, _notes: &[NoteAt], _audio_passes_through: &mut [Frame]) {}

    fn state(&self) -> Result<Vec<u8>, Refused> {
        Ok(self.contents.clone())
    }

    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused> {
        if self.forgets_now() {
            self.contents = state.to_vec();
            self.at_its_next_poll = Some(FORGOTTEN.to_vec());
        } else {
            self.at_its_next_poll = Some(state.to_vec());
        }
        Ok(())
    }

    fn latency_frames(&self) -> u32 {
        0
    }

    fn tail_frames(&self) -> u32 {
        0
    }

    fn reset(&mut self) {}

    fn open_window(&mut self, _title: &str) -> Result<(), Refused> {
        Ok(())
    }

    fn edits(&mut self) -> Vec<Edit> {
        self.polled();
        std::mem::take(&mut self.edits)
    }
}

struct Quieter {
    level: f32,
}

impl Plugin for Quieter {
    fn render(&mut self, _an_effect_takes_no_notes: &[NoteAt], audio: &mut [Frame]) {
        for frame in audio {
            *frame = Frame { left: frame.left * self.level, right: frame.right * self.level };
        }
    }

    fn state(&self) -> Result<Vec<u8>, Refused> {
        Ok(self.level.to_le_bytes().to_vec())
    }

    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused> {
        self.level = level_from(state)?;
        Ok(())
    }

    fn latency_frames(&self) -> u32 {
        0
    }

    fn tail_frames(&self) -> u32 {
        0
    }

    fn reset(&mut self) {}
}

struct ToldTime {
    now: Transport,
}

pub fn told_time_frame(now: Transport) -> Frame {
    Frame { left: now.sample as f32, right: if now.playing { now.tempo as f32 } else { 0.0 } }
}

impl Plugin for ToldTime {
    fn render(&mut self, _notes: &[NoteAt], audio: &mut [Frame]) {
        for (offset, frame) in audio.iter_mut().enumerate() {
            *frame = told_time_frame(self.now.after(offset));
        }
    }

    fn told(&mut self, now: Transport) {
        self.now = now;
    }

    fn state(&self) -> Result<Vec<u8>, Refused> {
        Ok(Vec::new())
    }

    fn set_state(&mut self, _state: &[u8]) -> Result<(), Refused> {
        Ok(())
    }

    fn latency_frames(&self) -> u32 {
        0
    }

    fn tail_frames(&self) -> u32 {
        0
    }

    fn reset(&mut self) {}
}

struct Lagging {
    line: Vec<Frame>,
    latency: usize,
    next: usize,
    edits: Vec<Edit>,
}

impl Lagging {
    fn by(latency: usize) -> Lagging {
        let mut lagging = Lagging { line: vec![Frame::SILENCE; LAGGING_AT_MOST_FRAMES], latency, next: 0, edits: Vec::new() };
        lagging.lagging_by(latency);
        lagging
    }

    fn lagging_by(&mut self, latency: usize) {
        self.latency = latency.clamp(1, LAGGING_AT_MOST_FRAMES);
        self.reset();
    }
}

fn latency_from(state: &[u8]) -> Result<usize, Refused> {
    let bytes: [u8; 4] = state.try_into().map_err(|_| Refused(format!("a lagging fake's latency is 4 bytes, not {}", state.len())))?;
    Ok(u32::from_le_bytes(bytes) as usize)
}

impl Plugin for Lagging {
    fn render(&mut self, _an_effect_takes_no_notes: &[NoteAt], audio: &mut [Frame]) {
        for frame in audio {
            *frame = std::mem::replace(&mut self.line[self.next], *frame);
            self.next = (self.next + 1) % self.latency;
        }
    }

    fn state(&self) -> Result<Vec<u8>, Refused> {
        Ok((self.latency as u32).to_le_bytes().to_vec())
    }

    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused> {
        self.lagging_by(latency_from(state)?);
        Ok(())
    }

    fn latency_frames(&self) -> u32 {
        self.latency as u32
    }

    fn tail_frames(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.line.fill(Frame::SILENCE);
        self.next = 0;
    }

    fn open_window(&mut self, _title: &str) -> Result<(), Refused> {
        self.lagging_by(2 * self.latency);
        self.edits.extend([Edit::Began, Edit::Changed, Edit::Ended]);
        Ok(())
    }

    fn edits(&mut self) -> Vec<Edit> {
        std::mem::take(&mut self.edits)
    }
}

struct Brittle {
    quieter: Quieter,
    runs: usize,
}

impl Plugin for Brittle {
    fn render(&mut self, notes: &[NoteAt], audio: &mut [Frame]) {
        self.runs += 1;
        if self.runs == BRITTLE_BREAKS_ON_RUN {
            std::process::abort();
        }
        self.quieter.render(notes, audio);
    }

    fn state(&self) -> Result<Vec<u8>, Refused> {
        self.quieter.state()
    }

    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused> {
        self.quieter.set_state(state)
    }

    fn latency_frames(&self) -> u32 {
        self.quieter.latency_frames()
    }

    fn tail_frames(&self) -> u32 {
        self.quieter.tail_frames()
    }

    fn reset(&mut self) {}
}

struct Chatty {
    tone: Tone,
}

fn said_on_stdout(line: &str) {
    let mut stdout = io::stdout().lock();
    let _a_plugin_ignores_whether_its_print_went_anywhere = writeln!(stdout, "{line}").and_then(|()| stdout.flush());
}

impl Chatty {
    fn loaded(setup: Setup) -> Chatty {
        said_on_stdout(CHATTY_SAYS_AS_IT_LOADS);
        Chatty { tone: Tone::new(setup) }
    }
}

impl Plugin for Chatty {
    fn render(&mut self, notes: &[NoteAt], out: &mut [Frame]) {
        said_on_stdout(CHATTY_SAYS_AS_IT_RENDERS);
        self.tone.render(notes, out);
    }

    fn state(&self) -> Result<Vec<u8>, Refused> {
        self.tone.state()
    }

    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused> {
        self.tone.set_state(state)
    }

    fn latency_frames(&self) -> u32 {
        self.tone.latency_frames()
    }

    fn tail_frames(&self) -> u32 {
        self.tone.tail_frames()
    }

    fn reset(&mut self) {
        self.tone.reset();
    }
}

struct Sounds {
    tone: Tone,
    picked: usize,
    edits: Vec<Edit>,
}

fn sound_at_level(level: f32) -> Option<usize> {
    SOUNDS_LISTED.iter().position(|(_, listed_level)| *listed_level == level)
}

impl Plugin for Sounds {
    fn render(&mut self, notes: &[NoteAt], out: &mut [Frame]) {
        self.tone.render(notes, out);
    }

    fn state(&self) -> Result<Vec<u8>, Refused> {
        self.tone.state()
    }

    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused> {
        self.tone.set_state(state)?;
        self.picked = sound_at_level(self.tone.level).unwrap_or(self.picked);
        self.edits.push(Edit::Replaced);
        Ok(())
    }

    fn latency_frames(&self) -> u32 {
        self.tone.latency_frames()
    }

    fn tail_frames(&self) -> u32 {
        self.tone.tail_frames()
    }

    fn reset(&mut self) {
        self.tone.reset();
    }

    fn open_window(&mut self, _title: &str) -> Result<(), Refused> {
        let next = (self.picked + 1) % SOUNDS_LISTED.len();
        self.pick_preset(i32::try_from(next).unwrap_or_default())
    }

    fn edits(&mut self) -> Vec<Edit> {
        std::mem::take(&mut self.edits)
    }
}

impl Probed for Sounds {
    fn presets(&self) -> Vec<Preset> {
        SOUNDS_LISTED
            .iter()
            .zip(0..)
            .map(|((name, _), number)| Preset { number, name: (*name).to_string() })
            .collect()
    }

    fn pick_preset(&mut self, number: i32) -> Result<(), Refused> {
        let presets = self.presets();
        let picked = preset_numbered(&presets, number)?;
        let at = presets.iter().position(|preset| preset == picked).unwrap_or_default();
        self.picked = at;
        self.tone.level = SOUNDS_LISTED[at].1;
        self.edits.push(Edit::Replaced);
        Ok(())
    }
}

static KEYS_DOWN_IN_ITS_WINDOW: Mutex<Vec<KeyDown>> = Mutex::new(Vec::new());

fn pump() -> Vec<Pressed> {
    let keys_down = std::mem::take(&mut *KEYS_DOWN_IN_ITS_WINDOW.lock().unwrap_or_else(PoisonError::into_inner));
    keys_down.iter().filter_map(|down| sent_to_saw(down, false)).collect()
}

fn key_down(key: &str, key_code: u16, command: bool) -> KeyDown {
    KeyDown { key: key.to_string(), key_code, command, shift: false, option: false, control: false, repeat: false }
}

fn typist_presses() -> [KeyDown; 3] {
    [key_down(" ", SPACE_KEY_CODE, false), key_down("k", K_KEY_CODE, false), key_down("s", S_KEY_CODE, true)]
}

struct Typist {
    tone: Tone,
}

impl Plugin for Typist {
    fn render(&mut self, notes: &[NoteAt], audio: &mut [Frame]) {
        self.tone.render(notes, audio);
    }

    fn state(&self) -> Result<Vec<u8>, Refused> {
        self.tone.state()
    }

    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused> {
        self.tone.set_state(state)
    }

    fn latency_frames(&self) -> u32 {
        self.tone.latency_frames()
    }

    fn tail_frames(&self) -> u32 {
        self.tone.tail_frames()
    }

    fn reset(&mut self) {
        self.tone.reset();
    }

    fn open_window(&mut self, _title: &str) -> Result<(), Refused> {
        KEYS_DOWN_IN_ITS_WINDOW.lock().unwrap_or_else(PoisonError::into_inner).extend(typist_presses());
        Ok(())
    }
}

struct Programs {
    tone: Tone,
    picked: usize,
}

fn program_state(picked: usize) -> Vec<u8> {
    format!("sound={:?}", PROGRAMS_LISTED[picked].0).into_bytes()
}

fn program_from(state: &[u8]) -> Result<usize, Refused> {
    (0..PROGRAMS_LISTED.len())
        .find(|picked| program_state(*picked) == state)
        .ok_or_else(|| Refused("the fake with programs names one of its sounds in its state".to_string()))
}

impl Programs {
    fn picks(&mut self, picked: usize) {
        self.picked = picked;
        self.tone.level = PROGRAMS_LISTED[picked].1;
    }
}

impl Plugin for Programs {
    fn render(&mut self, notes: &[NoteAt], out: &mut [Frame]) {
        self.tone.render(notes, out);
    }

    fn state(&self) -> Result<Vec<u8>, Refused> {
        Ok(program_state(self.picked))
    }

    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused> {
        let picked = program_from(state)?;
        self.picks(picked);
        Ok(())
    }

    fn latency_frames(&self) -> u32 {
        0
    }

    fn tail_frames(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.tone.reset();
    }

    fn open_window(&mut self, _title: &str) -> Result<(), Refused> {
        self.picks((self.picked + 1) % PROGRAMS_LISTED.len());
        Ok(())
    }

    fn parameters(&self) -> Vec<Parameter> {
        vec![Parameter {
            id: PROGRAM_PARAMETER,
            name: "Program".to_string(),
            value: self.picked as f32,
            least: 0.0,
            most: (PROGRAMS_LISTED.len() - 1) as f32,
            unit: String::new(),
            writable: true,
            logarithmic: false,
            can_ramp: false,
            value_names: PROGRAMS_LISTED.iter().map(|(name, _)| (*name).to_string()).collect(),
        }]
    }
}

impl Probed for Programs {
    fn present_preset(&self) -> Option<Preset> {
        Some(Preset { number: i32::try_from(self.picked).unwrap_or_default(), name: PROGRAMS_LISTED[self.picked].0.to_string() })
    }

    fn set_parameter(&mut self, id: u32, value: f32) -> Result<(), Refused> {
        let picked = (id == PROGRAM_PARAMETER)
            .then(|| value.round())
            .filter(|value| (0.0..PROGRAMS_LISTED.len() as f32).contains(value))
            .ok_or_else(|| Refused(format!("the fake with programs has no parameter {id} that takes {value}")))?;
        self.picks(picked as usize);
        Ok(())
    }

    fn change_program(&mut self, program: u8) -> Result<(), Refused> {
        if usize::from(program) < PROGRAMS_LISTED.len() {
            self.picks(usize::from(program));
        }
        Ok(())
    }
}

struct Controls {
    tone: Tone,
    unnamed: f32,
    edits: Vec<Edit>,
}

fn control(id: u32, name: &str, value: f32, unit: &str) -> Parameter {
    Parameter { id, name: name.to_string(), value, least: 0.0, most: FULL_LEVEL, unit: unit.to_string(), writable: true, logarithmic: false, can_ramp: false, value_names: Vec::new() }
}

impl Plugin for Controls {
    fn render(&mut self, notes: &[NoteAt], out: &mut [Frame]) {
        self.tone.render(notes, out);
    }

    fn state(&self) -> Result<Vec<u8>, Refused> {
        self.tone.state()
    }

    fn set_state(&mut self, state: &[u8]) -> Result<(), Refused> {
        self.tone.set_state(state)
    }

    fn latency_frames(&self) -> u32 {
        0
    }

    fn tail_frames(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.tone.reset();
    }

    fn edits(&mut self) -> Vec<Edit> {
        std::mem::take(&mut self.edits)
    }

    fn parameters(&self) -> Vec<Parameter> {
        let meter = Parameter { writable: false, ..control(METER_CONTROL, "Meter", self.tone.level, "gain") };
        vec![control(LEVEL_CONTROL, "Level", self.tone.level, "gain"), control(UNNAMED_CONTROL, "Param 2", self.unnamed, ""), meter]
    }

    fn turn_parameter(&mut self, id: u32, value: f32) -> Result<(), Refused> {
        self.set_parameter(id, value)?;
        self.edits.push(Edit::Changed);
        if id == UNNAMED_CONTROL {
            self.edits.push(Edit::Relisted);
        }
        Ok(())
    }
}

impl Probed for Controls {
    fn set_parameter(&mut self, id: u32, value: f32) -> Result<(), Refused> {
        match id {
            LEVEL_CONTROL => self.tone.level = value,
            UNNAMED_CONTROL => self.unnamed = value,
            _ => return Err(Refused(format!("the fake with controls has no parameter {id}"))),
        }
        Ok(())
    }
}
