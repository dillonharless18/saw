use std::f32::consts::TAU;

pub const VOICE_RATE: u32 = 16_000;
const LOW_HARMONICS: usize = 2;
pub const HUM_TONIC_MIDI: f32 = 45.5;
const HUM_HARMONICS_DB: [f32; 10] = [0.0, -1.0, -7.0, -14.0, -22.0, -30.0, -33.0, -35.0, -35.0, -38.0];
const SUNG_HARMONICS_DB: [f32; 10] = [0.0, 0.0, -6.0, -4.0, -12.0, -16.0, -22.0, -26.0, -28.0, -32.0];
const NOTE_DBFS: f32 = -31.0;
const ROOM_DBFS: f32 = -60.0;
const VIBRATO_HZ: f32 = 6.0;
const VIBRATO_SEMITONES: f32 = 0.25;
const VIBRATO_AFTER_SECONDS: f32 = 0.15;
const WOBBLE_LOW_DB: f32 = 1.8;
const WOBBLE_UPPER_DB: f32 = -1.0;
const REARTICULATION_SECONDS: f32 = 0.09;
const REARTICULATION_LOW_DB: f32 = 1.4;
const REARTICULATION_UPPER_DB: f32 = 10.0;
const SCOOP_SEMITONES: f32 = 1.2;
const SCOOP_SECONDS: f32 = 0.09;
const LONG_SCOOP_SEMITONES: f32 = 4.0;
const LONG_SCOOP_SECONDS: f32 = 0.25;
const SLIDE_SECONDS: f32 = 0.08;
const OVERSHOOT_SEMITONES: f32 = 0.8;
const OVERSHOOT_SECONDS: f32 = 0.12;
const FADE_SECONDS: f32 = 0.03;
const CONSONANT_SECONDS: f32 = 0.05;
const CONSONANT_DB: f32 = -24.0;
const SUNG_TAKES_NOTES: &str = include_str!("../../../saw-core/tests/fixtures/heard-notes-test-sung.txt");
const LOWEST_SUNG_PITCH: f32 = 40.0;
const SHORTEST_SUNG_MS: f32 = 200.0;
const PHRASE_STARTS: [usize; 4] = [0, 7, 14, 21];
const LONG_SCOOP_INTO: usize = 7;
const BREATH_GAP_SECONDS: f32 = 0.12;
const LONGEST_NOTE_SECONDS: f32 = 0.7;
const ROOM_SEED: u32 = 0x1234_5679;
const CONSONANT_SEED: u32 = 0x7f4a_7c15;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Joined {
    AfterABreath,
    Legato,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoicedNote {
    pub start_seconds: f32,
    pub end_seconds: f32,
    pub pitch: f32,
    pub joined: Joined,
    pub long_scoop: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Moment {
    pitch: f32,
    low_db: f32,
    upper_db: f32,
    level: f32,
}

fn gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

fn hz_of(midi: f32) -> f32 {
    440.0 * 2f32.powf((midi - 69.0) / 12.0)
}

fn raised_cosine(through: f32) -> f32 {
    if (0.0..=1.0).contains(&through) { 0.5 - 0.5 * (TAU * through).cos() } else { 0.0 }
}

fn eased(through: f32) -> f32 {
    let through = through.clamp(0.0, 1.0);
    through * through * (3.0 - 2.0 * through)
}

pub fn noise(seed: u32) -> impl Iterator<Item = f32> {
    std::iter::successors(Some(seed), |&state| {
        let state = state ^ (state << 13);
        let state = state ^ (state >> 17);
        Some(state ^ (state << 5))
    })
    .skip(1)
    .map(|state| state as f32 / u32::MAX as f32 * 2.0 - 1.0)
}

fn rearticulated(note: &VoicedNote, before: Option<&VoicedNote>) -> bool {
    note.joined == Joined::Legato && before.is_some_and(|before| (before.pitch - note.pitch).abs() < 0.5)
}

fn glide_from(note: &VoicedNote, before: Option<&VoicedNote>) -> (f32, f32) {
    match before {
        _ if note.long_scoop => (note.pitch - LONG_SCOOP_SEMITONES, LONG_SCOOP_SECONDS),
        Some(before) if note.joined == Joined::Legato && !rearticulated(note, Some(before)) => (before.pitch, SLIDE_SECONDS),
        _ => (note.pitch - SCOOP_SEMITONES, SCOOP_SECONDS),
    }
}

fn vibrato(note: &VoicedNote, at: f32) -> f32 {
    let settled = (at - note.start_seconds - VIBRATO_AFTER_SECONDS).max(0.0);
    let steadied = eased((note.end_seconds - at) / VIBRATO_AFTER_SECONDS);
    (TAU * VIBRATO_HZ * settled).sin() * eased(settled / VIBRATO_AFTER_SECONDS) * steadied
}

fn overshoot(note: &VoicedNote, from: f32, glide: f32, since: f32) -> f32 {
    let slid_up = note.joined == Joined::Legato && !note.long_scoop && from < note.pitch - 0.5;
    if slid_up { OVERSHOOT_SEMITONES * raised_cosine(0.5 * (since - glide) / OVERSHOOT_SECONDS).sqrt() } else { 0.0 }
}

fn pitch_at(note: &VoicedNote, before: Option<&VoicedNote>, at: f32) -> f32 {
    let since = at - note.start_seconds;
    let (from, glide) = glide_from(note, before);
    from + (note.pitch - from) * eased(since / glide) + overshoot(note, from, glide, since) + VIBRATO_SEMITONES * vibrato(note, at)
}

fn rearticulation(notes: &[VoicedNote], index: usize, at: f32) -> f32 {
    let dip = |onset: &VoicedNote| raised_cosine((at - onset.start_seconds) / REARTICULATION_SECONDS + 0.5);
    let before = index.checked_sub(1).map(|n| &notes[n]);
    let into_next = notes.get(index + 1).filter(|next| rearticulated(next, Some(&notes[index]))).map_or(0.0, dip);
    let out_of_last = if rearticulated(&notes[index], before) { dip(&notes[index]) } else { 0.0 };
    into_next.max(out_of_last)
}

fn level(notes: &[VoicedNote], index: usize, at: f32) -> f32 {
    let note = &notes[index];
    let joined_from = note.joined == Joined::Legato && index > 0;
    let joined_on = notes.get(index + 1).is_some_and(|next| next.joined == Joined::Legato);
    let fade_in = if joined_from { 1.0 } else { eased((at - note.start_seconds) / FADE_SECONDS) };
    let fade_out = if joined_on { 1.0 } else { eased((note.end_seconds - at) / FADE_SECONDS) };
    fade_in * fade_out
}

fn moment(notes: &[VoicedNote], at: f32) -> Option<Moment> {
    let index = notes.iter().position(|note| (note.start_seconds..note.end_seconds).contains(&at))?;
    let note = &notes[index];
    let wobble = vibrato(note, at);
    let dip = rearticulation(notes, index, at);
    Some(Moment {
        pitch: pitch_at(note, index.checked_sub(1).map(|n| &notes[n]), at),
        low_db: WOBBLE_LOW_DB * wobble - REARTICULATION_LOW_DB * dip,
        upper_db: WOBBLE_UPPER_DB * wobble - REARTICULATION_UPPER_DB * dip,
        level: level(notes, index, at),
    })
}

fn voiced(notes: &[VoicedNote], harmonics_db: &[f32], rate: u32) -> Vec<f32> {
    let length = notes.last().map_or(0, |note| ((note.end_seconds + 0.5) * rate as f32) as usize);
    let steady: f32 = harmonics_db.iter().map(|db| gain(*db).powi(2) / 2.0).sum::<f32>().sqrt();
    let scale = gain(NOTE_DBFS) / steady;
    let room = gain(ROOM_DBFS) * 3f32.sqrt();
    let mut phase = 0.0_f64;
    (0..length)
        .zip(noise(ROOM_SEED))
        .map(|(n, hiss)| {
            let at = n as f32 / rate as f32;
            let Some(moment) = moment(notes, at) else { return room * hiss };
            phase = (phase + f64::from(hz_of(moment.pitch)) / f64::from(rate)).fract();
            let tone: f32 = harmonics_db
                .iter()
                .enumerate()
                .map(|(k, db)| {
                    let shaped = if k < LOW_HARMONICS { moment.low_db } else { moment.upper_db };
                    gain(db + shaped) * (std::f64::consts::TAU * phase * (k + 1) as f64).sin() as f32
                })
                .sum();
            scale * moment.level * tone + room * hiss
        })
        .collect()
}

fn consonants(notes: &[VoicedNote], samples: &mut [f32], rate: u32) {
    let level = gain(NOTE_DBFS + CONSONANT_DB) * 3f32.sqrt();
    let length = (CONSONANT_SECONDS * rate as f32) as usize;
    for (note, seed) in notes.iter().zip(CONSONANT_SEED..) {
        let at = (note.start_seconds * rate as f32) as usize;
        let burst: Vec<f32> = noise(seed).take(length).collect();
        let high: Vec<f32> = burst.windows(2).map(|pair| pair[1] - pair[0]).collect();
        for (n, sample) in high.iter().enumerate() {
            if let Some(out) = samples.get_mut((at + n).saturating_sub(length / 2)) {
                *out += level * sample * raised_cosine(n as f32 / high.len() as f32);
            }
        }
    }
}

fn hummed(notes: &[VoicedNote]) -> Vec<f32> {
    voiced(notes, &HUM_HARMONICS_DB, VOICE_RATE)
}

fn sung(notes: &[VoicedNote]) -> Vec<f32> {
    let mut samples = voiced(notes, &SUNG_HARMONICS_DB, VOICE_RATE);
    consonants(notes, &mut samples, VOICE_RATE);
    samples
}

const DO: f32 = 0.0;
const RE: f32 = 2.0;
const MI: f32 = 4.0;
const FA: f32 = 5.0;
const SOL: f32 = 7.0;
const LA: f32 = 9.0;

pub const TWINKLE: [f32; 28] = [
    DO, DO, SOL, SOL, LA, LA, SOL, FA, FA, MI, MI, RE, RE, DO, SOL, SOL, FA, FA, MI, MI, RE, SOL, SOL, FA, FA, MI, MI,
    RE,
];

pub const HUMMED_ONSETS_MS: [f32; 28] = [
    467.0, 1137.0, 1797.0, 2457.0, 3117.0, 3787.0, 4437.0, 5937.0, 6587.0, 7227.0, 7877.0, 8577.0, 9217.0, 9877.0,
    11427.0, 12087.0, 12797.0, 13487.0, 14177.0, 14847.0, 15497.0, 17057.0, 17727.0, 18407.0, 19087.0, 19757.0,
    20457.0, 21127.0,
];

fn joined_at(index: usize) -> Joined {
    if index < PHRASE_STARTS[1] || PHRASE_STARTS.contains(&index) { Joined::AfterABreath } else { Joined::Legato }
}

pub fn the_made_hums_notes() -> Vec<VoicedNote> {
    (0..TWINKLE.len())
        .map(|n| {
            let start_seconds = HUMMED_ONSETS_MS[n] / 1_000.0;
            let next = HUMMED_ONSETS_MS.get(n + 1).map(|ms| ms / 1_000.0);
            let held_until = match (next, joined_at(n + 1)) {
                (Some(next), Joined::Legato) => next,
                (Some(next), Joined::AfterABreath) => next - BREATH_GAP_SECONDS,
                (None, _) => f32::MAX,
            };
            VoicedNote {
                start_seconds,
                end_seconds: held_until.min(start_seconds + LONGEST_NOTE_SECONDS),
                pitch: HUM_TONIC_MIDI + TWINKLE[n],
                joined: joined_at(n),
                long_scoop: n == LONG_SCOOP_INTO,
            }
        })
        .collect()
}

pub fn the_made_hum() -> Vec<f32> {
    hummed(&the_made_hums_notes())
}

pub fn the_sung_takes_notes() -> Vec<VoicedNote> {
    SUNG_TAKES_NOTES
        .lines()
        .map(|line| {
            let numbers: Vec<f32> = line.split_whitespace().filter_map(|word| word.parse().ok()).collect();
            (numbers[0], numbers[1], numbers[2])
        })
        .filter(|&(_, length, pitch)| pitch >= LOWEST_SUNG_PITCH && length >= SHORTEST_SUNG_MS)
        .map(|(start, length, pitch)| VoicedNote {
            start_seconds: start / 1_000.0,
            end_seconds: (start + length) / 1_000.0,
            pitch,
            joined: Joined::AfterABreath,
            long_scoop: false,
        })
        .collect()
}

pub fn the_made_sung_take() -> Vec<f32> {
    sung(&the_sung_takes_notes())
}
