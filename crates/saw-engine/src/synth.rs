use std::f32::consts::TAU;

const VOICES: usize = 16;

const SETTLED_BELOW: f32 = 1e-6;

const FULL: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Wave {
    Saw,
    TwoSaws { apart: f32 },
    Pulse { width: f32 },
    Fm { depth: f32, ratio: f32 },
    Sines { levels: [f32; SINE_HARMONICS.len()] },
}

const SINE_HARMONICS: [f32; 5] = [1.0, 2.0, 3.0, 4.0, 6.0];
const FEWEST_SAMPLES_A_CYCLE: f32 = 2.5;
const VIBRATO_HZ: f32 = 5.2;
const VIBRATO_IN_S: f32 = 0.35;

const FM_BEND_LEFT_ONCE_SETTLED: f32 = 0.3;
const FM_OVERTONE_CEILING_OF_RATE: f32 = 0.45;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Patch {
    wave: Wave,
    gain: f32,
    attack_s: f32,
    decay_s: f32,
    sustain_level: f32,
    release_s: f32,
    settled_cutoff_hz: f32,
    opening_cutoff_hz: f32,
    opening_fades_s: f32,
    sine_under: f32,
    vibrato_depth: f32,
    breath: f32,
}

impl Patch {
    const fn plain(
        wave: Wave,
        gain: f32,
        (attack_s, decay_s, sustain_level, release_s): (f32, f32, f32, f32),
        (settled_cutoff_hz, opening_cutoff_hz, opening_fades_s): (f32, f32, f32),
    ) -> Patch {
        Patch {
            wave,
            gain,
            attack_s,
            decay_s,
            sustain_level,
            release_s,
            settled_cutoff_hz,
            opening_cutoff_hz,
            opening_fades_s,
            sine_under: 0.0,
            vibrato_depth: 0.0,
            breath: 0.0,
        }
    }
}

pub const SYNTH: Patch = Patch::plain(Wave::Saw, 0.2, (0.005, 0.12, 0.7, 0.08), (2_500.0, 2_500.0, 1.0));

pub const BASS: Patch = Patch {
    sine_under: 0.9,
    ..Patch::plain(Wave::Saw, 0.24, (0.004, 0.25, 0.8, 0.06), (220.0, 1_600.0, 0.09))
};

pub const SUB_BASS: Patch = Patch::plain(
    Wave::Fm { depth: 0.35, ratio: 1.0 },
    0.3,
    (0.004, 1.6, 0.0, 0.4),
    (1_200.0, 1_200.0, 0.3),
);

pub const ELECTRIC_PIANO: Patch = Patch::plain(
    Wave::Fm { depth: 2.4, ratio: 1.0 },
    0.26,
    (0.003, 1.6, 0.1, 0.15),
    (6_000.0, 6_000.0, 0.2),
);

pub const ORGAN: Patch = Patch::plain(
    Wave::Sines { levels: [1.0, 0.7, 0.45, 0.3, 0.15] },
    0.11,
    (0.004, 0.05, 1.0, 0.02),
    (8_000.0, 8_000.0, 1.0),
);

pub const BELL: Patch = Patch::plain(
    Wave::Fm { depth: 3.0, ratio: 4.0 },
    0.22,
    (0.001, 2.2, 0.0, 0.5),
    (9_000.0, 9_000.0, 0.6),
);

pub const WARM_PAD: Patch = Patch::plain(
    Wave::TwoSaws { apart: 0.004 },
    0.2,
    (0.35, 0.5, 0.85, 0.7),
    (1_400.0, 1_400.0, 1.0),
);

pub const STRINGS: Patch = Patch::plain(
    Wave::TwoSaws { apart: 0.006 },
    0.17,
    (0.09, 0.3, 0.9, 0.3),
    (4_800.0, 4_800.0, 1.0),
);

pub const PLUCK: Patch = Patch::plain(Wave::Saw, 0.3, (0.002, 0.5, 0.0, 0.08), (500.0, 6_000.0, 0.07));

pub const LEAD: Patch = Patch::plain(
    Wave::Pulse { width: 0.5 },
    0.16,
    (0.005, 0.1, 0.85, 0.1),
    (5_000.0, 5_000.0, 1.0),
);

pub const BRASS: Patch = Patch::plain(Wave::Saw, 0.21, (0.04, 0.2, 0.85, 0.1), (4_200.0, 250.0, 0.09));

pub const FLUTE: Patch = Patch {
    vibrato_depth: 0.004,
    breath: 0.5,
    ..Patch::plain(Wave::Fm { depth: 0.5, ratio: 1.0 }, 0.24, (0.05, 0.2, 0.85, 0.1), (2_600.0, 2_600.0, 0.3))
};

const fn sax(settled_cutoff_hz: f32, gain: f32, breath: f32) -> Patch {
    Patch {
        vibrato_depth: 0.005,
        breath,
        ..Patch::plain(Wave::Pulse { width: 0.28 }, gain, (0.025, 0.2, 0.85, 0.09), (settled_cutoff_hz, 350.0, 0.04))
    }
}

pub const ALTO_SAX: Patch = sax(3_200.0, 0.15, 0.6);
pub const TENOR_SAX: Patch = sax(1_800.0, 0.16, 0.8);
pub const BARITONE_SAX: Patch = sax(950.0, 0.18, 1.2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteKey {
    pub track: u32,
    pub pitch: u8,
    pub start_tick: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Stage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Missed {
    FadedOutWhileHeld,
    DyingAway,
    Held,
}

#[derive(Clone, Copy)]
struct Voice {
    stage: Stage,
    key: NoteKey,
    level_slot: usize,
    level_once_its_track_is_gone: Option<f32>,
    end_frame: u64,
    phase: f32,
    phase_step: f32,
    second_phase: f32,
    second_step: f32,
    vibrato_phase: f32,
    vibrato_come_in: f32,
    breath_noise: u32,
    fm_depth: f32,
    velocity_gain: f32,
    env: f32,
    lowpass: f32,
    patch: Patch,
    attack_step: f32,
    decay_step: f32,
    release_step: f32,
    settled_lowpass_coeff: f32,
    lowpass_opening_above_settled: f32,
    opening_left: f32,
    opening_left_falls_by: f32,
}

impl Voice {
    fn is_held(&self) -> bool {
        !matches!(self.stage, Stage::Idle | Stage::Release)
    }

    fn how_missed(&self) -> Missed {
        if self.stage == Stage::Sustain && self.env <= 0.0 {
            Missed::FadedOutWhileHeld
        } else if !self.is_held() {
            Missed::DyingAway
        } else {
            Missed::Held
        }
    }

    fn keep_a_level_of_its_own(&mut self, level: f32) {
        self.level_once_its_track_is_gone.get_or_insert(level);
    }

    fn tune(&mut self, pitch: u8, patch: Patch, sample_rate: f32) {
        let sr = sample_rate;
        let freq = hz_of(pitch);
        let (first, second) = oscillators_against_the_pitch(patch.wave);
        self.phase_step = freq * first / sr;
        self.second_step = freq * second / sr;
        self.fm_depth = match patch.wave {
            Wave::Fm { depth, ratio } => fm_depth_within_the_ceiling(depth, ratio, freq, sr),
            Wave::Saw | Wave::TwoSaws { .. } | Wave::Pulse { .. } | Wave::Sines { .. } => 0.0,
        };
    }

    fn strike(&mut self, key: NoteKey, patch: Patch, velocity: u8, sample_rate: f32) {
        let sr = sample_rate;
        let cutoff_coeff = lowpass_coeff_at(patch.settled_cutoff_hz, sr);
        self.stage = Stage::Attack;
        self.breath_noise = breath_seed(key);
        self.velocity_gain = velocity as f32 / 127.0;
        self.patch = patch;
        self.attack_step = 1.0 / (patch.attack_s * sr);
        self.decay_step = (1.0 - patch.sustain_level) / (patch.decay_s * sr);
        self.release_step = 1.0 / (patch.release_s * sr);
        self.settled_lowpass_coeff = cutoff_coeff;
        self.lowpass_opening_above_settled = lowpass_coeff_at(patch.opening_cutoff_hz, sr) - cutoff_coeff;
        self.opening_left = 1.0;
        self.opening_left_falls_by = (-1.0 / (patch.opening_fades_s * sr)).exp();
    }

    fn take_over(&mut self, key: NoteKey, patch: Patch, level_slot: usize, velocity: u8, end_frame: u64, sample_rate: f32) {
        let loudness = self.env * self.velocity_gain;
        let opening_left = self.opening_left;
        *self = Voice {
            key,
            level_slot,
            end_frame,
            level_once_its_track_is_gone: None,
            vibrato_phase: 0.0,
            vibrato_come_in: 0.0,
            ..*self
        };
        self.tune(key.pitch, patch, sample_rate);
        self.strike(key, patch, velocity, sample_rate);
        (self.stage, self.env) = attack_from(loudness, self.velocity_gain);
        self.opening_left = opening_from(opening_left, self.env);
    }

    fn next_sample(&mut self, frame: u64, levels: &[f32], sample_rate: f32) -> f32 {
        if self.stage == Stage::Idle {
            return 0.0;
        }
        if frame >= self.end_frame {
            self.stage = Stage::Release;
        }
        let Some((stage, env)) = self.next_envelope() else {
            *self = Voice::IDLE;
            return 0.0;
        };
        (self.stage, self.env) = (stage, env);
        let vibrato = self.next_vibrato_ratio(sample_rate);
        let (step, second_step) = (self.phase_step * vibrato, self.second_step * vibrato);
        let wave = self.wave(step, second_step);
        advance(&mut self.second_phase, second_step);
        let raw = self.with_breath(wave);
        let sine = sine_under_the_saw(self.phase, self.patch.sine_under);
        advance(&mut self.phase, step);
        self.next_lowpass(raw);
        let level = self.level_once_its_track_is_gone.unwrap_or(levels[self.level_slot]);
        (self.lowpass + sine) * self.env * self.velocity_gain * level * self.patch.gain
    }

    fn next_envelope(&self) -> Option<(Stage, f32)> {
        match self.stage {
            Stage::Idle => None,
            Stage::Attack => {
                let env = self.env + self.attack_step;
                Some(if env >= 1.0 { (Stage::Decay, 1.0) } else { (Stage::Attack, env) })
            }
            Stage::Decay => {
                let (env, sustain_level) = (self.env - self.decay_step, self.patch.sustain_level);
                Some(if env <= sustain_level { (Stage::Sustain, sustain_level) } else { (Stage::Decay, env) })
            }
            Stage::Sustain => Some((Stage::Sustain, self.env)),
            Stage::Release => {
                let env = self.env - self.release_step;
                if env <= 0.0 { None } else { Some((Stage::Release, env)) }
            }
        }
    }

    fn next_vibrato_ratio(&mut self, sample_rate: f32) -> f32 {
        if self.patch.vibrato_depth > 0.0 {
            advance(&mut self.vibrato_phase, VIBRATO_HZ / sample_rate);
            self.vibrato_come_in = (self.vibrato_come_in + 1.0 / (VIBRATO_IN_S * sample_rate)).min(1.0);
            ON_PITCH + self.patch.vibrato_depth * self.vibrato_come_in * (TAU * self.vibrato_phase).sin()
        } else {
            ON_PITCH
        }
    }

    fn wave(&self, step: f32, second_step: f32) -> f32 {
        match self.patch.wave {
            Wave::Saw => poly_blep_saw(self.phase, step),
            Wave::TwoSaws { .. } => 0.5 * (poly_blep_saw(self.phase, step) + poly_blep_saw(self.second_phase, second_step)),
            Wave::Pulse { width } => pulse_as_a_saw_less_itself_later(self.phase, width, step),
            Wave::Fm { .. } => (TAU * self.phase + self.fm_bend() * (TAU * self.second_phase).sin()).sin(),
            Wave::Sines { levels } => stacked_sines(levels, self.phase, self.phase_step),
        }
    }

    fn fm_bend(&self) -> f32 {
        self.fm_depth * self.velocity_gain * (FM_BEND_LEFT_ONCE_SETTLED + (1.0 - FM_BEND_LEFT_ONCE_SETTLED) * self.opening_left)
    }

    fn with_breath(&mut self, wave: f32) -> f32 {
        if self.patch.breath > 0.0 {
            wave + self.patch.breath * next_white_noise(&mut self.breath_noise)
        } else {
            wave
        }
    }

    fn next_lowpass(&mut self, raw: f32) {
        self.lowpass += (self.settled_lowpass_coeff + self.lowpass_opening_above_settled * self.opening_left) * (raw - self.lowpass);
        self.opening_left = opening_left_after(self.opening_left, self.opening_left_falls_by);
    }

    const IDLE: Voice = Voice {
        stage: Stage::Idle,
        key: NoteKey {
            track: 0,
            pitch: 0,
            start_tick: 0,
        },
        level_slot: 0,
        level_once_its_track_is_gone: None,
        end_frame: 0,
        phase: 0.0,
        phase_step: 0.0,
        second_phase: 0.0,
        second_step: 0.0,
        vibrato_phase: 0.0,
        vibrato_come_in: 0.0,
        breath_noise: NEVER_ZERO,
        fm_depth: 0.0,
        velocity_gain: 0.0,
        env: 0.0,
        lowpass: 0.0,
        patch: SYNTH,
        attack_step: 0.0,
        decay_step: 0.0,
        release_step: 0.0,
        settled_lowpass_coeff: 0.0,
        lowpass_opening_above_settled: 0.0,
        opening_left: 0.0,
        opening_left_falls_by: 0.0,
    };
}

pub struct PolySynth {
    voices: [Voice; VOICES],
    sample_rate: f32,
}

fn missed_least(voices: &[Voice]) -> usize {
    (0..voices.len())
        .min_by(|&a, &b| {
            let (a, b) = (&voices[a], &voices[b]);
            a.how_missed().cmp(&b.how_missed()).then(a.env.total_cmp(&b.env))
        })
        .unwrap_or(0)
}

fn holds(voices: &[Voice], key: NoteKey, patch: Patch) -> bool {
    voices.iter().any(|v| v.is_held() && v.key == key && v.patch == patch)
}

fn retain(
    voices: &mut [Voice],
    place_of: impl Fn(NoteKey) -> Option<(u64, usize, Patch)>,
    slot_of: impl Fn(u32) -> Option<usize>,
    levels_before: &[f32],
) {
    for v in voices.iter_mut().filter(|v| v.stage != Stage::Idle) {
        match place_of(v.key).filter(|(_, _, patch)| v.is_held() && *patch == v.patch) {
            Some((end_frame, level_slot, _)) => {
                v.end_frame = end_frame;
                v.level_slot = level_slot;
            }
            None => {
                v.stage = Stage::Release;
                match slot_of(v.key.track) {
                    Some(level_slot) => v.level_slot = level_slot,
                    None => v.keep_a_level_of_its_own(levels_before[v.level_slot]),
                }
            }
        }
    }
}

fn release_all(voices: &mut [Voice]) {
    for v in voices.iter_mut().filter(|v| v.stage != Stage::Idle) {
        v.stage = Stage::Release;
    }
}

fn mix(voices: &mut [Voice], frame: u64, levels: &[f32], sample_rate: f32) -> f32 {
    voices
        .iter_mut()
        .fold(0.0, |mix, voice| mix + voice.next_sample(frame, levels, sample_rate))
}

impl PolySynth {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            voices: [Voice::IDLE; VOICES],
            sample_rate: sample_rate as f32,
        }
    }

    pub fn note_on(&mut self, key: NoteKey, patch: Patch, level_slot: usize, velocity: u8, end_frame: u64) {
        let slot = self
            .voices
            .iter()
            .position(|v| v.stage == Stage::Idle)
            .unwrap_or_else(|| missed_least(&self.voices));
        let voice = &mut self.voices[slot];
        *voice = Voice {
            key,
            level_slot,
            end_frame,
            ..Voice::IDLE
        };
        voice.tune(key.pitch, patch, self.sample_rate);
        voice.strike(key, patch, velocity, self.sample_rate);
    }

    pub fn holds(&self, key: NoteKey, patch: Patch) -> bool {
        holds(&self.voices, key, patch)
    }

    pub fn retain(
        &mut self,
        place_of: impl Fn(NoteKey) -> Option<(u64, usize, Patch)>,
        slot_of: impl Fn(u32) -> Option<usize>,
        levels_before: &[f32],
    ) {
        retain(&mut self.voices, place_of, slot_of, levels_before);
    }

    pub fn release_all(&mut self) {
        release_all(&mut self.voices);
    }

    pub fn reset(&mut self) {
        self.voices = [Voice::IDLE; VOICES];
    }

    pub fn next_sample(&mut self, frame: u64, levels: &[f32]) -> f32 {
        mix(&mut self.voices, frame, levels, self.sample_rate)
    }
}

fn attack_from(loudness: f32, velocity_gain: f32) -> (Stage, f32) {
    let env = if velocity_gain > 0.0 { loudness / velocity_gain } else { 0.0 };
    if env >= FULL { (Stage::Decay, env) } else { (Stage::Attack, env) }
}

fn opening_from(opening_left: f32, env: f32) -> f32 {
    opening_left.max(FULL - env.min(FULL))
}

fn takes_over(held: Option<NoteKey>, new: NoteKey) -> bool {
    match held {
        None => true,
        Some(held) if new.start_tick == held.start_tick => new.pitch < held.pitch,
        Some(held) => new.start_tick > held.start_tick,
    }
}

fn voice_of_track(voices: &[Voice], track: u32) -> usize {
    voices
        .iter()
        .position(|v| v.stage != Stage::Idle && v.key.track == track)
        .or_else(|| voices.iter().position(|v| v.stage == Stage::Idle))
        .unwrap_or_else(|| missed_least(voices))
}

pub struct OneNoteSynth<const VOICES: usize> {
    voices: [Voice; VOICES],
    sample_rate: f32,
}

impl<const VOICES: usize> OneNoteSynth<VOICES> {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            voices: [Voice::IDLE; VOICES],
            sample_rate: sample_rate as f32,
        }
    }

    pub fn note_on(&mut self, key: NoteKey, patch: Patch, level_slot: usize, velocity: u8, end_frame: u64) {
        let voice = &mut self.voices[voice_of_track(&self.voices, key.track)];
        let held = Some(voice.key).filter(|held| voice.is_held() && held.track == key.track);
        if takes_over(held, key) {
            voice.take_over(key, patch, level_slot, velocity, end_frame, self.sample_rate);
        }
    }

    pub fn retain(
        &mut self,
        place_of: impl Fn(NoteKey) -> Option<(u64, usize, Patch)>,
        slot_of: impl Fn(u32) -> Option<usize>,
        levels_before: &[f32],
    ) {
        retain(&mut self.voices, place_of, slot_of, levels_before);
    }

    pub fn release_all(&mut self) {
        release_all(&mut self.voices);
    }

    pub fn reset(&mut self) {
        self.voices = [Voice::IDLE; VOICES];
    }

    pub fn next_sample(&mut self, frame: u64, levels: &[f32]) -> f32 {
        mix(&mut self.voices, frame, levels, self.sample_rate)
    }
}

const A4_HZ: f32 = 440.0;
const A4_PITCH: f32 = 69.0;
const SEMITONES_AN_OCTAVE: f32 = 12.0;

fn hz_of(pitch: u8) -> f32 {
    A4_HZ * 2f32.powf((pitch as f32 - A4_PITCH) / SEMITONES_AN_OCTAVE)
}

const NO_SECOND_OSCILLATOR: f32 = 0.0;

fn oscillators_against_the_pitch(wave: Wave) -> (f32, f32) {
    match wave {
        Wave::TwoSaws { apart } => (1.0 - apart, 1.0 + apart),
        Wave::Fm { ratio, .. } => (1.0, ratio),
        Wave::Saw | Wave::Pulse { .. } | Wave::Sines { .. } => (1.0, NO_SECOND_OSCILLATOR),
    }
}

fn fm_depth_within_the_ceiling(depth: f32, ratio: f32, hz: f32, sample_rate: f32) -> f32 {
    depth.min(((FM_OVERTONE_CEILING_OF_RATE * sample_rate / hz - 1.0) / ratio - 1.0).max(0.0))
}

const ON_PITCH: f32 = 1.0;

fn pulse_as_a_saw_less_itself_later(phase: f32, width: f32, step: f32) -> f32 {
    let later = if phase + width < 1.0 { phase + width } else { phase + width - 1.0 };
    poly_blep_saw(phase, step) - poly_blep_saw(later, step)
}

fn stacked_sines(levels: [f32; SINE_HARMONICS.len()], phase: f32, unwavering_step: f32) -> f32 {
    let mut sum = 0.0;
    for (times, level) in SINE_HARMONICS.iter().zip(levels) {
        if plays_truly(*times, unwavering_step) {
            sum += level * (TAU * times * phase).sin();
        }
    }
    sum
}

fn plays_truly(harmonic: f32, step: f32) -> bool {
    harmonic * step * FEWEST_SAMPLES_A_CYCLE < 1.0
}

fn sine_under_the_saw(phase: f32, amount: f32) -> f32 {
    if amount > 0.0 { -(TAU * phase).sin() * amount } else { 0.0 }
}

fn opening_left_after(opening_left: f32, opening_left_falls_by: f32) -> f32 {
    if opening_left > SETTLED_BELOW { opening_left * opening_left_falls_by } else { 0.0 }
}

fn breath_seed(key: NoteKey) -> u32 {
    ((key.start_tick as u32).wrapping_mul(2_654_435_761) ^ (u32::from(key.pitch) << 8) ^ (key.track << 16)) | NEVER_ZERO
}

const NEVER_ZERO: u32 = 1;

fn lowpass_coeff_at(hz: f32, sample_rate: f32) -> f32 {
    1.0 - (-TAU * hz / sample_rate).exp()
}

fn next_white_noise(state: &mut u32) -> f32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    *state as f32 / (u32::MAX as f32 / 2.0) - 1.0
}

fn advance(phase: &mut f32, step: f32) {
    *phase += step;
    if *phase >= 1.0 {
        *phase -= 1.0;
    }
}

fn poly_blep_saw(phase: f32, step: f32) -> f32 {
    let mut value = 2.0 * phase - 1.0;
    if phase < step {
        let t = phase / step;
        value -= t + t - t * t - 1.0;
    } else if phase > 1.0 - step {
        let t = (phase - 1.0) / step;
        value -= t * t + t + t + 1.0;
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voice(stage: Stage, env: f32) -> Voice {
        Voice {
            stage,
            env,
            attack_step: 0.25,
            decay_step: 0.25,
            release_step: 0.25,
            patch: Patch { sustain_level: 0.5, ..SYNTH },
            ..Voice::IDLE
        }
    }

    #[test]
    fn an_attack_rises_by_its_step_and_on_reaching_full_moves_on_to_the_decay() {
        assert_eq!(voice(Stage::Attack, 0.5).next_envelope(), Some((Stage::Attack, 0.75)));
        assert_eq!(voice(Stage::Attack, 0.75).next_envelope(), Some((Stage::Decay, 1.0)));
        assert_eq!(voice(Stage::Attack, 0.9).next_envelope(), Some((Stage::Decay, 1.0)));
    }

    #[test]
    fn a_decay_falls_by_its_step_and_on_reaching_the_sustain_level_holds_there() {
        assert_eq!(voice(Stage::Decay, 1.0).next_envelope(), Some((Stage::Decay, 0.75)));
        assert_eq!(voice(Stage::Decay, 0.75).next_envelope(), Some((Stage::Sustain, 0.5)));
        assert_eq!(voice(Stage::Decay, 0.6).next_envelope(), Some((Stage::Sustain, 0.5)));
        assert_eq!(voice(Stage::Sustain, 0.5).next_envelope(), Some((Stage::Sustain, 0.5)));
    }

    #[test]
    fn a_release_falls_by_its_step_and_is_over_once_it_reaches_silence() {
        assert_eq!(voice(Stage::Release, 0.5).next_envelope(), Some((Stage::Release, 0.25)));
        assert_eq!(voice(Stage::Release, 0.25).next_envelope(), None);
        assert_eq!(voice(Stage::Idle, 0.0).next_envelope(), None);
    }

    #[test]
    fn a_voice_past_its_notes_end_releases_and_once_released_is_idle_and_silent() {
        let mut releasing = Voice { end_frame: 10, ..voice(Stage::Sustain, 0.5) };
        releasing.next_sample(10, &[1.0], 48_000.0);
        assert_eq!((releasing.stage, releasing.env), (Stage::Release, 0.25));
        assert_eq!(releasing.next_sample(11, &[1.0], 48_000.0), 0.0);
        assert_eq!(releasing.stage, Stage::Idle);
    }

    #[test]
    fn a_notes_start_falls_by_its_closing_until_all_but_settled_and_then_is_gone() {
        assert_eq!(opening_left_after(1.0, 0.5), 0.5);
        assert_eq!(opening_left_after(2.0 * SETTLED_BELOW, 0.5), SETTLED_BELOW);
        assert_eq!(opening_left_after(SETTLED_BELOW, 0.5), 0.0);
    }

    #[test]
    fn a_notes_breath_is_seeded_the_same_every_time_another_for_another_track_and_never_zero() {
        let key = NoteKey { track: 1, pitch: 60, start_tick: 960 };
        assert_eq!(breath_seed(key), breath_seed(key));
        assert_ne!(breath_seed(key), breath_seed(NoteKey { track: 2, ..key }));
        assert_ne!(breath_seed(NoteKey { track: 0, pitch: 0, start_tick: 0 }), 0);
    }

    #[test]
    fn the_voice_stolen_is_one_faded_out_then_the_quietest_dying_away_then_the_quietest_held() {
        let mut voices = [voice(Stage::Sustain, 0.5); VOICES];
        voices[3] = voice(Stage::Attack, 0.0);
        voices[5] = voice(Stage::Sustain, 0.3);
        assert_eq!(missed_least(&voices), 3);
        voices[7] = voice(Stage::Release, 0.9);
        voices[9] = voice(Stage::Release, 0.4);
        assert_eq!(missed_least(&voices), 9);
        voices[11] = voice(Stage::Sustain, 0.0);
        assert_eq!(missed_least(&voices), 11);
    }

    #[test]
    fn a_half_wide_pulse_is_a_square_low_for_the_first_half_and_high_for_the_second() {
        assert_eq!(pulse_as_a_saw_less_itself_later(0.25, 0.5, 0.001), -1.0);
        assert_eq!(pulse_as_a_saw_less_itself_later(0.75, 0.5, 0.001), 1.0);
    }

    #[test]
    fn a_harmonic_plays_only_while_a_cycle_of_it_is_enough_samples() {
        assert!(plays_truly(1.0, 0.1));
        assert!(!plays_truly(4.0, 0.1));
        assert!(!plays_truly(6.0, 0.1));
    }

    #[test]
    fn the_sine_under_the_saw_falls_from_zero_as_the_saw_rises_from_its_lowest() {
        assert_eq!(sine_under_the_saw(0.25, 0.5), -0.5);
        assert_eq!(sine_under_the_saw(0.25, 0.0), 0.0);
        assert_eq!(poly_blep_saw(0.25, 0.001), -0.5);
    }

    const EVERY_PATCH: [Patch; 15] = [
        SYNTH, BASS, SUB_BASS, ELECTRIC_PIANO, ORGAN, BELL, WARM_PAD, STRINGS, PLUCK, LEAD, BRASS, FLUTE, ALTO_SAX,
        TENOR_SAX, BARITONE_SAX,
    ];

    #[test]
    fn every_fm_wave_is_bent_by_a_whole_number_times_its_pitch_so_that_the_note_keeps_its_pitch() {
        for patch in EVERY_PATCH {
            if let Wave::Fm { ratio, .. } = patch.wave {
                assert_eq!(ratio, ratio.round(), "{patch:?}");
            }
        }
    }

    #[test]
    fn a_high_fm_note_is_bent_less_so_that_its_overtones_stop_at_the_ceiling() {
        let (depth, ratio, sample_rate) = (3.0, 4.0, 48_000.0);
        let low = hz_of(57);
        assert_eq!(fm_depth_within_the_ceiling(depth, ratio, low, sample_rate), depth);
        let high = hz_of(96);
        let bent = fm_depth_within_the_ceiling(depth, ratio, high, sample_rate);
        assert!(bent < depth);
        let highest_overtone = high * (1.0 + ratio * (bent + 1.0));
        assert!((highest_overtone / (FM_OVERTONE_CEILING_OF_RATE * sample_rate) - 1.0).abs() < 1e-5);
        assert_eq!(fm_depth_within_the_ceiling(depth, ratio, hz_of(127), sample_rate), 0.0);
    }

    const HELD: NoteKey = NoteKey { track: 1, pitch: 40, start_tick: 960 };

    #[test]
    fn a_note_takes_over_from_one_that_started_before_it_whatever_its_pitch() {
        assert!(takes_over(None, HELD));
        assert!(takes_over(Some(HELD), NoteKey { start_tick: 961, pitch: 20, ..HELD }));
        assert!(takes_over(Some(HELD), NoteKey { start_tick: 961, pitch: 60, ..HELD }));
        assert!(!takes_over(Some(HELD), NoteKey { start_tick: 959, pitch: 60, ..HELD }));
        assert!(!takes_over(Some(HELD), NoteKey { start_tick: 959, pitch: 20, ..HELD }));
    }

    #[test]
    fn of_notes_that_start_together_the_lowest_is_kept_whatever_order_they_come_in() {
        assert!(takes_over(Some(HELD), NoteKey { pitch: 39, ..HELD }));
        assert!(!takes_over(Some(HELD), NoteKey { pitch: 41, ..HELD }));
        assert!(!takes_over(Some(HELD), HELD));
    }

    #[test]
    fn a_note_taking_over_starts_its_attack_as_loud_as_the_voice_was() {
        assert_eq!(attack_from(0.0, 0.5), (Stage::Attack, 0.0));
        assert_eq!(attack_from(0.4, 0.8), (Stage::Attack, 0.5));
        assert_eq!(attack_from(0.4, 0.4), (Stage::Decay, 1.0));
        assert_eq!(attack_from(0.6, 0.4), (Stage::Decay, 1.5));
        assert_eq!(attack_from(0.4, 0.0), (Stage::Attack, 0.0));
    }

    #[test]
    fn a_note_taking_over_opens_the_filter_again_as_far_as_its_attack_has_to_rise() {
        assert_eq!(opening_from(0.0, 0.0), 1.0);
        assert_eq!(opening_from(0.0, 0.75), 0.25);
        assert_eq!(opening_from(0.5, 0.75), 0.5);
        assert_eq!(opening_from(0.0, 1.5), 0.0);
    }

    #[test]
    fn a_track_keeps_to_the_voice_sounding_its_note_else_takes_an_idle_one_else_the_one_missed_least() {
        let sounding = |track: u32, stage: Stage, env: f32| Voice { key: NoteKey { track, ..HELD }, ..voice(stage, env) };
        let mut voices = [sounding(5, Stage::Sustain, 0.5), Voice::IDLE, sounding(7, Stage::Release, 0.2), Voice::IDLE];
        assert_eq!(voice_of_track(&voices, 7), 2);
        assert_eq!(voice_of_track(&voices, 9), 1);
        voices[1] = sounding(8, Stage::Sustain, 0.5);
        voices[3] = sounding(6, Stage::Sustain, 0.5);
        assert_eq!(voice_of_track(&voices, 9), 2);
    }

    #[test]
    fn a_voice_whose_track_is_gone_keeps_the_first_level_it_was_given() {
        let mut dying = voice(Stage::Release, 0.5);
        dying.keep_a_level_of_its_own(0.7);
        dying.keep_a_level_of_its_own(0.2);
        assert_eq!(dying.level_once_its_track_is_gone, Some(0.7));
    }
}
