use std::fmt::Write;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use crate::plugin::Frame;

const SECONDS_A_MINUTE: f64 = 60.0;
const QUARTER_NOTE: u32 = 4;
const HEARD_ABOVE: f32 = 0.001;
const WAV_HEADER_BYTES: u32 = 36;
const PCM: u16 = 1;
const CHANNELS: u16 = 2;
const BITS: u16 = 16;
const BYTES_A_SAMPLE: u32 = BITS as u32 / 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Meter {
    pub beats_a_bar: u32,
    pub note_value: u32,
}

impl Meter {
    pub const FOUR_FOUR: Meter = Meter { beats_a_bar: 4, note_value: QUARTER_NOTE };

    fn quarter_beats_a_bar(self) -> f64 {
        f64::from(self.beats_a_bar.max(1)) * f64::from(QUARTER_NOTE) / f64::from(self.note_value.max(1))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: u64,
    pub end: u64,
}

impl Span {
    fn wrapped(self, sample: u64) -> u64 {
        match self.end.checked_sub(self.start) {
            Some(length) if length > 0 && sample >= self.end => self.start + (sample - self.end) % length,
            _ => sample,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transport {
    pub playing: bool,
    pub sample: u64,
    pub tempo: f64,
    pub meter: Meter,
    pub cycle: Option<Span>,
}

impl Transport {
    pub const STOPPED: Transport = Transport { playing: false, sample: 0, tempo: 0.0, meter: Meter::FOUR_FOUR, cycle: None };

    pub fn after(self, frames: usize) -> Transport {
        if !self.playing {
            return self;
        }
        let moved = self.sample.saturating_add(frames as u64);
        Transport { sample: self.cycle.map_or(moved, |span| span.wrapped(moved)), ..self }
    }
}

#[repr(C)]
pub(crate) struct HeldTransport {
    playing: AtomicBool,
    sample: AtomicU64,
    tempo: AtomicU64,
    beats_a_bar: AtomicU32,
    note_value: AtomicU32,
    cycling: AtomicBool,
    cycle_start: AtomicU64,
    cycle_end: AtomicU64,
}

impl HeldTransport {
    pub(crate) fn holding(now: Transport) -> HeldTransport {
        let held = HeldTransport {
            playing: AtomicBool::new(false),
            sample: AtomicU64::new(0),
            tempo: AtomicU64::new(0),
            beats_a_bar: AtomicU32::new(0),
            note_value: AtomicU32::new(0),
            cycling: AtomicBool::new(false),
            cycle_start: AtomicU64::new(0),
            cycle_end: AtomicU64::new(0),
        };
        held.store(now);
        held
    }

    pub(crate) fn store(&self, now: Transport) {
        let cycle = now.cycle.unwrap_or(Span { start: 0, end: 0 });
        self.playing.store(now.playing, Ordering::Relaxed);
        self.sample.store(now.sample, Ordering::Relaxed);
        self.tempo.store(now.tempo.to_bits(), Ordering::Relaxed);
        self.beats_a_bar.store(now.meter.beats_a_bar, Ordering::Relaxed);
        self.note_value.store(now.meter.note_value, Ordering::Relaxed);
        self.cycling.store(now.cycle.is_some(), Ordering::Relaxed);
        self.cycle_start.store(cycle.start, Ordering::Relaxed);
        self.cycle_end.store(cycle.end, Ordering::Relaxed);
    }

    pub(crate) fn load(&self) -> Transport {
        let cycle = Span { start: self.cycle_start.load(Ordering::Relaxed), end: self.cycle_end.load(Ordering::Relaxed) };
        Transport {
            playing: self.playing.load(Ordering::Relaxed),
            sample: self.sample.load(Ordering::Relaxed),
            tempo: f64::from_bits(self.tempo.load(Ordering::Relaxed)),
            meter: Meter { beats_a_bar: self.beats_a_bar.load(Ordering::Relaxed), note_value: self.note_value.load(Ordering::Relaxed) },
            cycle: self.cycling.load(Ordering::Relaxed).then_some(cycle),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Position {
    pub beat: f64,
    pub tempo: f64,
    pub bar_downbeat: f64,
    pub samples_to_next_beat: u32,
    pub beats_a_bar: u32,
    pub note_value: u32,
    pub sample: f64,
}

fn beats_at(sample: f64, tempo: f64, sample_rate: u32) -> f64 {
    if tempo > 0.0 && sample_rate > 0 { sample / f64::from(sample_rate) * tempo / SECONDS_A_MINUTE } else { 0.0 }
}

fn samples_to_the_beat_after(beat: f64, tempo: f64, sample_rate: u32) -> u32 {
    if tempo > 0.0 { ((beat.ceil() - beat) * f64::from(sample_rate) * SECONDS_A_MINUTE / tempo).round() as u32 } else { 0 }
}

pub fn position(now: &Transport, sample_rate: u32) -> Position {
    let sample = now.sample as f64;
    let beat = beats_at(sample, now.tempo, sample_rate);
    let bar = now.meter.quarter_beats_a_bar();
    Position {
        beat,
        tempo: now.tempo,
        bar_downbeat: (beat / bar).floor() * bar,
        samples_to_next_beat: samples_to_the_beat_after(beat, now.tempo, sample_rate),
        beats_a_bar: now.meter.beats_a_bar.max(1),
        note_value: now.meter.note_value.max(1),
        sample,
    }
}

pub fn cycle_in_beats(now: &Transport, sample_rate: u32) -> Option<(f64, f64)> {
    now.cycle.map(|span| (beats_at(span.start as f64, now.tempo, sample_rate), beats_at(span.end as f64, now.tempo, sample_rate)))
}

pub fn played_on(told: Transport, frames: usize) -> Transport {
    Transport { cycle: None, ..told }.after(frames)
}

pub fn jumped(expected: Option<Transport>, now: &Transport) -> bool {
    expected.is_none_or(|expected| expected.playing != now.playing || expected.sample != now.sample)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Asked {
    pub beat_and_tempo: u64,
    pub musical_time: u64,
    pub transport: u64,
    pub transport_2: u64,
}

impl Asked {
    pub fn since(self, before: Asked) -> Asked {
        Asked {
            beat_and_tempo: self.beat_and_tempo.saturating_sub(before.beat_and_tempo),
            musical_time: self.musical_time.saturating_sub(before.musical_time),
            transport: self.transport.saturating_sub(before.transport),
            transport_2: self.transport_2.saturating_sub(before.transport_2),
        }
    }

    pub fn anything(&self) -> bool {
        self.beat_and_tempo + self.musical_time + self.transport + self.transport_2 > 0
    }
}

pub fn loudness_each_second(audio: &[Frame], sample_rate: u32) -> Vec<f32> {
    audio
        .chunks(sample_rate.max(1) as usize)
        .map(|second| second.iter().map(|frame| frame.left.abs().max(frame.right.abs())).fold(0.0, f32::max))
        .collect()
}

pub fn heard(loudness: &[f32]) -> bool {
    loudness.iter().any(|peak| *peak > HEARD_ABOVE)
}

fn sample_16(value: f32) -> [u8; 2] {
    ((value.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16).to_le_bytes()
}

pub fn wav(audio: &[Frame], sample_rate: u32) -> Vec<u8> {
    let block_align = u32::from(CHANNELS) * BYTES_A_SAMPLE;
    let most_frames = ((u32::MAX - WAV_HEADER_BYTES) / block_align) as usize;
    let audio = &audio[..audio.len().min(most_frames)];
    let data_bytes = audio.len() as u32 * block_align;
    let mut bytes = Vec::with_capacity(data_bytes as usize + WAV_HEADER_BYTES as usize + 8);
    bytes.extend(b"RIFF");
    bytes.extend((WAV_HEADER_BYTES + data_bytes).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16_u32.to_le_bytes());
    bytes.extend(PCM.to_le_bytes());
    bytes.extend(CHANNELS.to_le_bytes());
    bytes.extend(sample_rate.to_le_bytes());
    bytes.extend((sample_rate * block_align).to_le_bytes());
    bytes.extend((block_align as u16).to_le_bytes());
    bytes.extend(BITS.to_le_bytes());
    bytes.extend(b"data");
    bytes.extend(data_bytes.to_le_bytes());
    bytes.extend(audio.iter().flat_map(|frame| sample_16(frame.left).into_iter().chain(sample_16(frame.right))));
    bytes
}

fn utf16_le(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn utf16_be(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_be_bytes).collect()
}

fn holds(bytes: &[u8], wanted: &[u8]) -> bool {
    !wanted.is_empty() && bytes.windows(wanted.len()).any(|window| window == wanted)
}

fn capitalised(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

fn spellings(word: &str) -> [String; 3] {
    [word.to_string(), word.to_lowercase(), capitalised(&word.to_lowercase())]
}

pub fn shows_in_state(state: &[u8], word: &str) -> bool {
    spellings(word)
        .iter()
        .flat_map(|spelling| [spelling.as_bytes().to_vec(), utf16_le(spelling), utf16_be(spelling)])
        .any(|wanted| holds(state, &wanted))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pass {
    pub told: Option<(Transport, Asked)>,
    pub loudness: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Played {
    pub plugin: String,
    pub initialised_in_seconds: f64,
    pub state_bytes: usize,
    pub passes: Vec<Pass>,
}

fn peaks(loudness: &[f32]) -> String {
    loudness.iter().map(|peak| format!("{peak:.3}")).collect::<Vec<_>>().join(" ")
}

fn asked_words(asked: Asked) -> String {
    if !asked.anything() {
        return "asked for no time".to_string();
    }
    format!(
        "asked for beat and tempo: {}, musical time: {}, transport: {}, transport (2): {}",
        asked.beat_and_tempo, asked.musical_time, asked.transport, asked.transport_2
    )
}

fn told_words(told: Option<(Transport, Asked)>) -> String {
    told.map_or_else(
        || "Told no time".to_string(),
        |(now, asked)| {
            let going = if now.playing { "playing from" } else { "stopped at" };
            format!("Told {} bpm, {}/{}, {going} bar 1: {}", now.tempo, now.meter.beats_a_bar, now.meter.note_value, asked_words(asked))
        },
    )
}

pub fn report(played: &Played) -> String {
    let mut text = format!(
        "{}: initialised in {:.1} s, saved state {} bytes\n",
        played.plugin, played.initialised_in_seconds, played.state_bytes
    );
    for pass in &played.passes {
        let sound = if heard(&pass.loudness) { "made sound" } else { "silent" };
        let _writing_to_a_string_cannot_fail = writeln!(text, "{}; {sound}; peak each second: {}", told_words(pass.told), peaks(&pass.loudness));
    }
    text
}

pub fn state_report(state: &[u8], words: &[String]) -> String {
    let mut text = format!("Saved state: {} bytes\n", state.len());
    for word in words {
        let seen = if shows_in_state(state, word) { "readable in it" } else { "not readable in it" };
        let _writing_to_a_string_cannot_fail = writeln!(text, "{word:?}: {seen}");
    }
    text
}
