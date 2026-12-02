use std::f32::consts::TAU;

use saw_core::{Note, PPQ, PlacedSungNote, Project, Sound, TimeSignature, hummed_pass};
use saw_engine::{SungNote, hear, hear_analysed_at};

const THE_HUM: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/test-hum.wav");
const THE_SUNG_TAKE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/test-sung.wav");
const A2: f32 = 45.0;
const ONSET_TOLERANCE_MS: f32 = 50.0;
const RIGHT_PITCH_WITHIN: f32 = 0.5;
const FULL_SCALE: f32 = 32_768.0;
const AT_8_KHZ: u32 = 8_000;
const TEMPO: f64 = 120.0;
const SAME_START_MS: f32 = 50.0;
const LIGHT_BREATH: [f32; 2] = [0.05, 0.1];
const BREATH_MOVES_A_START_MS: f32 = 80.0;
const BREATH_LOWEST_HZ: f32 = 1_000.0;
const BREATH_HIGHEST_HZ: f32 = 6_000.0;
const BREATH_FOLLOWS_THE_VOICE_WITHIN_SECONDS: f32 = 0.01;
const BREATH_SEED: u32 = 0x05a3_b1e5;

const DO: f32 = 0.0;
const RE: f32 = 2.0;
const MI: f32 = 4.0;
const FA: f32 = 5.0;
const SOL: f32 = 7.0;
const LA: f32 = 9.0;

const TWINKLE: [f32; 28] = [
    DO, DO, SOL, SOL, LA, LA, SOL, FA, FA, MI, MI, RE, RE, DO, SOL, SOL, FA, FA, MI, MI, RE, SOL, SOL, FA, FA, MI, MI,
    RE,
];

const HUMMED_ONSETS_MS: [f32; 28] = [
    467.0, 1137.0, 1797.0, 2457.0, 3117.0, 3787.0, 4437.0, 5937.0, 6587.0, 7227.0, 7877.0, 8577.0, 9217.0, 9877.0,
    11427.0, 12087.0, 12797.0, 13487.0, 14177.0, 14847.0, 15497.0, 17057.0, 17727.0, 18407.0, 19087.0, 19757.0,
    20457.0, 21127.0,
];

fn chunk(bytes: &[u8], id: &[u8; 4]) -> Option<(usize, usize)> {
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let size = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
        if &bytes[at..at + 4] == id {
            return Some((at + 8, size));
        }
        at += 8 + size + size % 2;
    }
    None
}

fn mono_16_bit(path: &str) -> (Vec<f32>, u32) {
    let bytes = std::fs::read(path).unwrap();
    assert_eq!((&bytes[0..4], &bytes[8..12]), (&b"RIFF"[..], &b"WAVE"[..]));
    let (format, _) = chunk(&bytes, b"fmt ").unwrap();
    let field = |offset: usize, width: usize| {
        bytes[format + offset..format + offset + width].iter().rev().fold(0, |n, b| n << 8 | u32::from(*b))
    };
    assert_eq!((field(2, 2), field(14, 2)), (1, 16), "one channel of 16-bit samples");
    let (data, size) = chunk(&bytes, b"data").unwrap();
    let samples = bytes[data..data + size]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| f32::from(i16::from_le_bytes(*pair)) / FULL_SCALE)
        .collect();
    (samples, field(4, 4))
}

struct HeardTake {
    notes: Vec<SungNote>,
    rate: u32,
}

impl HeardTake {
    fn of(path: &str) -> Self {
        let (samples, rate) = mono_16_bit(path);
        Self { notes: hear(&samples, rate), rate }
    }

    fn onset_ms(&self, note: &SungNote) -> f32 {
        note.start as f32 * 1_000.0 / self.rate as f32
    }

    fn ms_from(&self, note: &SungNote, onset_ms: f32) -> f32 {
        (self.onset_ms(note) - onset_ms).abs()
    }

    fn at(&self, onset_ms: f32) -> Option<&SungNote> {
        self.notes
            .iter()
            .filter(|note| self.ms_from(note, onset_ms) <= ONSET_TOLERANCE_MS)
            .min_by(|a, b| self.ms_from(a, onset_ms).total_cmp(&self.ms_from(b, onset_ms)))
    }

    fn against(&self, tune: &[f32], onsets_ms: &[f32]) -> Vec<Option<(f32, f32)>> {
        tune.iter()
            .zip(onsets_ms)
            .map(|(degree, onset)| self.at(*onset).map(|note| (note.pitch, A2 + degree)))
            .collect()
    }
}

fn offset_from_the_tune(matched: &[(f32, f32)]) -> f32 {
    matched.iter().map(|(heard, tune)| heard - tune).sum::<f32>() / matched.len() as f32
}

#[test]
fn the_recorded_hum_gives_twinkle_twinkle_with_90_percent_of_its_notes_on_time_and_in_tune() {
    let heard = HeardTake::of(THE_HUM);

    let matched: Vec<(f32, f32)> = heard.against(&TWINKLE, &HUMMED_ONSETS_MS).into_iter().flatten().collect();
    let offset = offset_from_the_tune(&matched);
    let right = matched.iter().filter(|(heard, tune)| (heard - offset - tune).abs() < RIGHT_PITCH_WITHIN).count();

    assert!(right * 10 >= TWINKLE.len() * 9, "{right} of {} notes right, offset {offset}", TWINKLE.len());
    let on_a_tune_note = heard
        .notes
        .iter()
        .filter(|note| HUMMED_ONSETS_MS.iter().any(|onset| heard.ms_from(note, *onset) <= ONSET_TOLERANCE_MS))
        .count();
    assert!(
        on_a_tune_note * 10 >= heard.notes.len() * 9,
        "{on_a_tune_note} of {} heard notes are tune notes",
        heard.notes.len()
    );
}

#[test]
fn the_sung_take_is_heard_and_its_notes_printed_for_the_report() {
    let heard = HeardTake::of(THE_SUNG_TAKE);

    for note in &heard.notes {
        eprintln!(
            "{:6.0} ms {:5.0} ms {:6.2}",
            heard.onset_ms(note),
            note.length as f32 * 1_000.0 / heard.rate as f32,
            note.pitch
        );
    }
    assert!(!heard.notes.is_empty());
}

fn landed(sung: &[SungNote], rate: u32) -> Vec<Note> {
    let placed: Vec<PlacedSungNote> = sung
        .iter()
        .map(|note| PlacedSungNote {
            start_frame: note.start as u64,
            end_frame: (note.start + note.length) as u64,
            pitch: note.pitch,
            loudness: note.loudness,
        })
        .collect();
    let mut project = Project::new(TEMPO, TimeSignature::new(4, 4));
    project.add_track_playing(Sound::Synth.track_name(), Sound::Synth);
    hummed_pass(&placed, rate, &project, &project.tracks()[0], false)
}

fn pitches(notes: &[Note]) -> Vec<u8> {
    notes.iter().map(|note| note.pitch).collect()
}

fn ms_of_ticks(ticks: u64) -> f32 {
    (ticks as f64 * 60_000.0 / (TEMPO * PPQ as f64)) as f32
}

fn furthest_start_moved_ms(heard: &[Note], expected: &[Note]) -> f32 {
    heard.iter().zip(expected).map(|(a, b)| ms_of_ticks(a.start_tick.abs_diff(b.start_tick))).fold(0.0, f32::max)
}

fn one_pole_kept(corner_hz: f32, rate: u32) -> f32 {
    (-TAU * corner_hz / rate as f32).exp()
}

fn level_followed(samples: &[f32], rate: u32) -> Vec<f32> {
    let kept = (-1.0 / (BREATH_FOLLOWS_THE_VOICE_WITHIN_SECONDS * rate as f32)).exp();
    samples
        .iter()
        .scan(0.0, |power: &mut f32, sample| {
            *power = kept * *power + (1.0 - kept) * sample * sample;
            Some(power.sqrt())
        })
        .collect()
}

fn white_noise(length: usize) -> impl Iterator<Item = f32> {
    std::iter::successors(Some(BREATH_SEED), |state| {
        let state = state ^ (state << 13);
        let state = state ^ (state >> 17);
        Some(state ^ (state << 5))
    })
    .skip(1)
    .take(length)
    .map(|state| state as f32 / u32::MAX as f32 * 2.0 - 1.0)
}

fn breath(length: usize, rate: u32) -> Vec<f32> {
    let above = one_pole_kept(BREATH_LOWEST_HZ, rate);
    let below = one_pole_kept(BREATH_HIGHEST_HZ, rate);
    let banded: Vec<f32> = white_noise(length)
        .scan((0.0, 0.0, 0.0), |(last_in, high, low), sample| {
            *high = above * (*high + sample - *last_in);
            *last_in = sample;
            *low = below * *low + (1.0 - below) * *high;
            Some(*low)
        })
        .collect();
    let rms = (banded.iter().map(|s| s * s).sum::<f32>() / banded.len().max(1) as f32).sqrt();
    banded.iter().map(|s| s / rms).collect()
}

fn breathy(voice: &[f32], rate: u32, breathiness: f32) -> Vec<f32> {
    voice
        .iter()
        .zip(level_followed(voice, rate))
        .zip(breath(voice.len(), rate))
        .map(|((voice, level), breath)| voice * (1.0 - breathiness) + breath * level * breathiness)
        .collect()
}

#[test]
fn a_lightly_breathy_sung_take_lands_the_clean_takes_notes() {
    let (clean, rate) = mono_16_bit(THE_SUNG_TAKE);
    let expected = landed(&hear(&clean, rate), rate);

    for breathiness in LIGHT_BREATH {
        let heard = landed(&hear(&breathy(&clean, rate, breathiness), rate), rate);

        assert_eq!(pitches(&heard), pitches(&expected), "at breathiness {breathiness}");
        let moved = furthest_start_moved_ms(&heard, &expected);
        assert!(moved <= BREATH_MOVES_A_START_MS, "a start moved {moved} ms at breathiness {breathiness}");
    }
}

#[test]
fn the_recorded_hum_lands_the_same_notes_analysed_at_8_khz() {
    let (hum, rate) = mono_16_bit(THE_HUM);
    let as_heard = landed(&hear(&hum, rate), rate);

    let at_8_khz = landed(&hear_analysed_at(&hum, rate, AT_8_KHZ), rate);

    assert_eq!(pitches(&at_8_khz), pitches(&as_heard));
    let moved = furthest_start_moved_ms(&at_8_khz, &as_heard);
    assert!(moved <= SAME_START_MS, "a start moved {moved} ms");
}

#[test]
fn the_sung_take_lands_other_notes_analysed_at_8_khz_so_hearing_stays_at_16_khz() {
    let (sung, rate) = mono_16_bit(THE_SUNG_TAKE);
    let as_heard = landed(&hear(&sung, rate), rate);

    let at_8_khz = landed(&hear_analysed_at(&sung, rate, AT_8_KHZ), rate);

    assert_ne!(pitches(&at_8_khz), pitches(&as_heard));
}
