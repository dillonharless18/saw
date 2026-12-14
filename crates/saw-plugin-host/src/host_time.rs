use std::fmt::Write;

use crate::plugin::Frame;

const SECONDS_A_MINUTE: f64 = 60.0;
const QUARTER_NOTE: u32 = 4;
const HEARD_ABOVE: f32 = 0.001;
const WAV_HEADER_BYTES: u32 = 36;
const PCM: u16 = 1;
const CHANNELS: u16 = 2;
const BITS: u16 = 16;
const BYTES_A_SAMPLE: u32 = BITS as u32 / 8;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Song {
    pub tempo: f64,
    pub beats_a_bar: u32,
    pub sample_rate: u32,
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

pub fn position(song: Song, sample: f64) -> Position {
    let beat = sample / f64::from(song.sample_rate) * song.tempo / SECONDS_A_MINUTE;
    let beats_a_bar = f64::from(song.beats_a_bar.max(1));
    let bar_downbeat = (beat / beats_a_bar).floor() * beats_a_bar;
    let samples_a_beat = f64::from(song.sample_rate) * SECONDS_A_MINUTE / song.tempo;
    Position {
        beat,
        tempo: song.tempo,
        bar_downbeat,
        samples_to_next_beat: ((beat.ceil() - beat) * samples_a_beat).round() as u32,
        beats_a_bar: song.beats_a_bar.max(1),
        note_value: QUARTER_NOTE,
        sample,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Asked {
    pub beat_and_tempo: u64,
    pub musical_time: u64,
    pub transport: u64,
    pub transport_2: u64,
}

impl Asked {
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
    pub told: Option<(Song, Asked)>,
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

fn told_words(told: Option<(Song, Asked)>) -> String {
    told.map_or_else(
        || "Told no time".to_string(),
        |(song, asked)| format!("Told {} bpm, {}/4, playing from bar 1: {}", song.tempo, song.beats_a_bar, asked_words(asked)),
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
