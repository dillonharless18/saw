use std::f32::consts::TAU;
use std::ops::{Range, RangeInclusive};

use saw_core::{Note, PlacedSungNote, Project, Sound, TimeSignature, hummed_pass};
use saw_engine::{SungNote, hear, hear_analysed_at};

use crate::made_voice::{HUMMED_ONSETS_MS, noise, HUM_TONIC_MIDI, Joined, TWINKLE, VOICE_RATE, VoicedNote, the_made_hum, the_made_hums_notes, the_made_sung_take, the_sung_takes_notes};
use crate::recorded_takes::{mono_16_bit, real_take};

const THE_HUM: &str = "test-hum.wav";
const THE_SUNG_TAKE: &str = "test-sung.wav";
const ANALYSIS_WINDOW: usize = 536;
const ANALYSIS_HOP: usize = 160;
const EAR_CORNER_HZ: f32 = 130.0;
const DIP_REACH_FRAMES: usize = 15;
const REAL_HUMS_RAW_DIPS_DB: RangeInclusive<f32> = 1.5..=2.0;
const REAL_HUMS_WEIGHTED_DIPS_DB: RangeInclusive<f32> = 2.0..=4.0;
const REAL_HUMS_RAW_WOBBLE_DB: f32 = 2.0;
const DIP_THE_HEARING_CUTS_AT_DB: f32 = 2.0;
const SHALLOWEST_WEIGHTED_DIP_WITHIN_DB_OF_THE_CUT: f32 = 0.5;
const A2: f32 = 45.0;
const ONSET_TOLERANCE_MS: f32 = 50.0;
const RIGHT_PITCH_WITHIN: f32 = 0.5;
const AT_8_KHZ: u32 = 8_000;
const TEMPO: f64 = 120.0;
const NO_KEY_SNAP: bool = false;
const SAME_START_MS: f32 = 50.0;
const LIGHT_BREATH: [f32; 2] = [0.05, 0.1];
const BREATH_MOVES_A_START_MS: f32 = 80.0;
const BREATH_LOWEST_HZ: f32 = 1_000.0;
const BREATH_HIGHEST_HZ: f32 = 6_000.0;
const BREATH_FOLLOWS_THE_VOICE_WITHIN_SECONDS: f32 = 0.01;
const BREATH_SEED: u32 = 0x05a3_b1e5;

struct HeardTake {
    notes: Vec<SungNote>,
    rate: u32,
}

impl HeardTake {
    fn of(samples: &[f32], rate: u32) -> Self {
        Self { notes: hear(samples, rate), rate }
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

fn the_hum_gives_twinkle_twinkle_with_90_percent_of_its_notes_on_time_and_in_tune(heard: &HeardTake) {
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

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32).sqrt()
}

fn decibels(level: f32) -> f32 {
    20.0 * level.max(1e-9).log10()
}

fn weighted_to_the_ear(window: &[f32]) -> Vec<f32> {
    let kept = (-TAU * EAR_CORNER_HZ / VOICE_RATE as f32).exp();
    window.windows(2).map(|pair| pair[1] - kept * pair[0]).collect()
}

fn smoothed(values: &[f32]) -> Vec<f32> {
    (0..values.len())
        .map(|n| {
            let near = &values[n.saturating_sub(1)..(n + 2).min(values.len())];
            near.iter().sum::<f32>() / near.len() as f32
        })
        .collect()
}

struct Contours {
    raw: Vec<f32>,
    weighted: Vec<f32>,
}

impl Contours {
    fn of(samples: &[f32]) -> Self {
        let windows: Vec<&[f32]> =
            (0..=(samples.len() - ANALYSIS_WINDOW) / ANALYSIS_HOP).map(|n| &samples[n * ANALYSIS_HOP..][..ANALYSIS_WINDOW]).collect();
        Self {
            raw: smoothed(&windows.iter().map(|window| decibels(rms(window))).collect::<Vec<_>>()),
            weighted: smoothed(&windows.iter().map(|window| decibels(rms(&weighted_to_the_ear(window)))).collect::<Vec<_>>()),
        }
    }

    fn frame_at(seconds: f32) -> usize {
        ((seconds * VOICE_RATE as f32) as usize).saturating_sub(ANALYSIS_WINDOW / 2) / ANALYSIS_HOP
    }
}

fn dip_depth(contour: &[f32], around: usize) -> f32 {
    assert!(around > DIP_REACH_FRAMES + 3 && around + DIP_REACH_FRAMES + 3 < contour.len(), "frame {around} is too near an end");
    let at = (around - 3..=around + 3).min_by(|&a, &b| contour[a].total_cmp(&contour[b])).unwrap();
    let highest = |frames: &[f32]| frames.iter().copied().fold(f32::MIN, f32::max);
    highest(&contour[at - DIP_REACH_FRAMES..=at]).min(highest(&contour[at..=at + DIP_REACH_FRAMES])) - contour[at]
}

fn swing(contour: &[f32], frames: Range<usize>) -> f32 {
    let part = &contour[frames];
    part.iter().copied().fold(f32::MIN, f32::max) - part.iter().copied().fold(f32::MAX, f32::min)
}

fn rearticulations(notes: &[VoicedNote]) -> Vec<f32> {
    notes
        .windows(2)
        .filter(|pair| pair[1].joined == Joined::Legato && (pair[1].pitch - pair[0].pitch).abs() < 0.5)
        .map(|pair| pair[1].start_seconds)
        .collect()
}

#[test]
fn the_made_hums_rearticulations_dip_as_little_raw_and_as_much_weighted_as_the_real_hums() {
    let notes = the_made_hums_notes();
    let contours = Contours::of(&the_made_hum());
    let onsets = rearticulations(&notes);
    assert!(onsets.len() >= 4, "{onsets:?}");

    let mut shallowest = f32::MAX;
    for onset in onsets {
        let at = Contours::frame_at(onset);
        let (raw, weighted) = (dip_depth(&contours.raw, at), dip_depth(&contours.weighted, at));
        assert!(REAL_HUMS_RAW_DIPS_DB.contains(&raw), "at {onset} s a raw dip of {raw} dB");
        assert!(REAL_HUMS_WEIGHTED_DIPS_DB.contains(&weighted), "at {onset} s a weighted dip of {weighted} dB");
        shallowest = shallowest.min(weighted);
    }
    assert!(
        shallowest <= DIP_THE_HEARING_CUTS_AT_DB + SHALLOWEST_WEIGHTED_DIP_WITHIN_DB_OF_THE_CUT,
        "the shallowest weighted dip is {shallowest} dB, easier than the real hum's"
    );
}

#[test]
fn the_made_hums_wobble_swings_its_raw_level_as_far_as_the_real_hums_and_its_weighted_level_less_than_a_cut() {
    let notes = the_made_hums_notes();
    let contours = Contours::of(&the_made_hum());

    let held_long: Vec<&VoicedNote> = notes.iter().filter(|note| note.end_seconds - note.start_seconds >= 0.6).collect();
    assert!(held_long.len() >= 4, "{} notes held long enough to wobble", held_long.len());

    for note in held_long {
        let held = Contours::frame_at(note.start_seconds + 0.25)..Contours::frame_at(note.end_seconds - 0.1);
        let (raw, weighted) = (swing(&contours.raw, held.clone()), swing(&contours.weighted, held));
        assert!(raw >= REAL_HUMS_RAW_WOBBLE_DB, "at {} s the raw level swings {raw} dB", note.start_seconds);
        assert!(weighted < DIP_THE_HEARING_CUTS_AT_DB, "at {} s the weighted level swings {weighted} dB", note.start_seconds);
    }
}

#[test]
fn the_made_hum_gives_every_note_of_twinkle_twinkle_on_time_and_in_tune_and_no_other() {
    let heard = HeardTake::of(&the_made_hum(), VOICE_RATE);

    let matched: Vec<Option<(f32, f32)>> = heard.against(&TWINKLE, &HUMMED_ONSETS_MS);
    let in_tune = matched.iter().flatten().filter(|(heard, tune)| (heard - HUM_TONIC_MIDI + A2 - tune).abs() < RIGHT_PITCH_WITHIN).count();

    assert_eq!(in_tune, TWINKLE.len(), "{:?}", heard.notes);
    assert_eq!(heard.notes.len(), TWINKLE.len(), "{:?}", heard.notes);
}

#[test]
fn the_real_hum_gives_twinkle_twinkle_with_90_percent_of_its_notes_on_time_and_in_tune_when_it_is_on_this_mac() {
    let Some(path) = real_take(THE_HUM) else { return };
    let (samples, rate) = mono_16_bit(&path);

    the_hum_gives_twinkle_twinkle_with_90_percent_of_its_notes_on_time_and_in_tune(&HeardTake::of(&samples, rate));
}

#[test]
fn the_made_sung_take_gives_each_of_its_notes_on_time_and_in_tune_and_no_other() {
    let notes = the_sung_takes_notes();
    let heard = HeardTake::of(&the_made_sung_take(), VOICE_RATE);

    for note in &notes {
        let found = heard.at(note.start_seconds * 1_000.0);
        assert!(
            found.is_some_and(|found| (found.pitch - note.pitch).abs() < RIGHT_PITCH_WITHIN),
            "{note:?} heard as {found:?}"
        );
    }
    assert_eq!(heard.notes.len(), notes.len(), "{:?}", heard.notes);
}

#[test]
fn the_real_sung_take_is_heard_and_its_notes_printed_for_the_report_when_it_is_on_this_mac() {
    let Some(path) = real_take(THE_SUNG_TAKE) else { return };
    let (samples, rate) = mono_16_bit(&path);
    let heard = HeardTake::of(&samples, rate);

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

fn a_project_with_a_synth_track() -> Project {
    let mut project = Project::new(TEMPO, TimeSignature::new(4, 4));
    project.add_track_playing(Sound::Synth.track_name(), Sound::Synth);
    project
}

fn landed(sung: &[SungNote], rate: u32) -> Vec<Note> {
    let placed: Vec<PlacedSungNote> = sung
        .iter()
        .map(|&SungNote { start, length, pitch, loudness }| PlacedSungNote {
            start_frame: start as u64,
            end_frame: (start + length) as u64,
            pitch,
            loudness,
        })
        .collect();
    let project = a_project_with_a_synth_track();
    hummed_pass(&placed, rate, &project, &project.tracks()[0], NO_KEY_SNAP)
}

fn pitches(notes: &[Note]) -> Vec<u8> {
    notes.iter().map(|note| note.pitch).collect()
}

fn furthest_start_moved_ms(heard: &[Note], expected: &[Note], rate: u32) -> f32 {
    let project = a_project_with_a_synth_track();
    let ms = |note: &Note| project.frame_at_tick(note.start_tick, rate) as f32 * 1_000.0 / rate as f32;
    heard.iter().zip(expected).map(|(a, b)| (ms(a) - ms(b)).abs()).fold(0.0, f32::max)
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
    noise(BREATH_SEED).take(length)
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

fn a_lightly_breathy_take_lands_the_clean_takes_notes(clean: &[f32], rate: u32) -> usize {
    let expected = landed(&hear(clean, rate), rate);

    for breathiness in LIGHT_BREATH {
        let heard = landed(&hear(&breathy(clean, rate, breathiness), rate), rate);

        assert_eq!(pitches(&heard), pitches(&expected), "at breathiness {breathiness}");
        let moved = furthest_start_moved_ms(&heard, &expected, rate);
        assert!(moved <= BREATH_MOVES_A_START_MS, "a start moved {moved} ms at breathiness {breathiness}");
    }
    expected.len()
}

fn the_hum_lands_the_same_notes_analysed_at_8_khz(hum: &[f32], rate: u32) -> usize {
    let as_heard = landed(&hear(hum, rate), rate);

    let at_8_khz = landed(&hear_analysed_at(hum, rate, AT_8_KHZ), rate);

    assert_eq!(pitches(&at_8_khz), pitches(&as_heard));
    let moved = furthest_start_moved_ms(&at_8_khz, &as_heard, rate);
    assert!(moved <= SAME_START_MS, "a start moved {moved} ms");
    as_heard.len()
}

#[test]
fn a_lightly_breathy_made_sung_take_lands_the_clean_takes_notes() {
    let landed = a_lightly_breathy_take_lands_the_clean_takes_notes(&the_made_sung_take(), VOICE_RATE);

    assert_eq!(landed, the_sung_takes_notes().len());
}

#[test]
fn a_lightly_breathy_real_sung_take_lands_the_clean_takes_notes_when_it_is_on_this_mac() {
    let Some(path) = real_take(THE_SUNG_TAKE) else { return };
    let (clean, rate) = mono_16_bit(&path);

    assert!(a_lightly_breathy_take_lands_the_clean_takes_notes(&clean, rate) > 0);
}

#[test]
fn the_made_hum_lands_the_same_notes_analysed_at_8_khz() {
    let landed = the_hum_lands_the_same_notes_analysed_at_8_khz(&the_made_hum(), VOICE_RATE);

    assert_eq!(landed, TWINKLE.len());
}

#[test]
fn the_real_hum_lands_the_same_notes_analysed_at_8_khz_when_it_is_on_this_mac() {
    let Some(path) = real_take(THE_HUM) else { return };
    let (hum, rate) = mono_16_bit(&path);

    assert!(the_hum_lands_the_same_notes_analysed_at_8_khz(&hum, rate) > 0);
}
