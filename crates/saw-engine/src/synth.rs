//! A small polyphonic synth: an oscillator → one-pole low-pass → ADSR, in
//! one of several sounds (patches). Fixed voice pool, so playing notes
//! never allocates on the audio thread.

use std::f32::consts::TAU;

const VOICES: usize = 16;

/// With less than this of a note's start left in it, the note has settled.
const SETTLED: f32 = 1e-6;

/// The wave a voice starts from, before its filter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Wave {
    /// A saw: every harmonic, bright and full.
    Saw,
    /// Two saws, one this far below the note's pitch and one as far above
    /// (as a share of it): they drift against each other, which is warmth.
    TwoSaws { apart: f32 },
    /// A pulse: up for `width` of each cycle and down for the rest. Half
    /// is a square (odd harmonics only, hollow); narrower is reedier.
    Pulse { width: f32 },
    /// A sine bent by another (FM), by up to `depth` for a note struck as
    /// hard as can be: the harder, the brighter. The other sine is at
    /// `ratio` times the note's pitch: 1 for a rounded tone, several for a
    /// glassy one (a whole number, so that the note keeps its pitch). The
    /// bend is at its most as the note starts and eases to `FM_SETTLED` of
    /// that, by the patch's `closing_s`. On a high note it is bent less:
    /// see `FM_REACH`.
    Fm { depth: f32, ratio: f32 },
    /// Sines stacked on the note's pitch, at `SINE_HARMONICS` times it and
    /// each this strong: an organ's drawbars.
    Sines { levels: [f32; SINE_HARMONICS.len()] },
}

/// The harmonics a wave of stacked sines has: the pitch, and these many times it.
const SINE_HARMONICS: [f32; 5] = [1.0, 2.0, 3.0, 4.0, 6.0];
/// A harmonic is left out once a cycle of it is fewer samples than this: too high to be played truly.
const FEWEST_SAMPLES_A_CYCLE: f32 = 2.5;
/// How fast a voice with vibrato wavers, and how long the waver takes to come in after a note starts.
const VIBRATO_HZ: f32 = 5.2;
const VIBRATO_IN_S: f32 = 0.35;

/// How much of an FM wave's bend is left once the note has settled.
const FM_SETTLED: f32 = 0.3;
/// The highest an FM wave's overtones are let reach, as a share of the
/// sample rate. Bent by b, a note's overtones run to about 1 + ratio × (b + 1)
/// times its pitch; a high note is bent less, so that they stop here and
/// do not fold back down as tones that are not the note's.
const FM_REACH: f32 = 0.45;

/// What makes one of the sounds a voice can have that sound: its wave, its
/// envelope, its filter and how loud it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Patch {
    /// The wave it starts from.
    wave: Wave,
    /// How loud a voice at full level is.
    gain: f32,
    attack_s: f32,
    decay_s: f32,
    /// The level a held note settles at, 0 to 1.
    sustain: f32,
    release_s: f32,
    /// Where the low-pass takes the top off once a note has settled.
    cutoff_hz: f32,
    /// Where the low-pass is as a note starts: above `cutoff_hz` for a
    /// pluck, which opens bright and closes; below it for a swell, which
    /// opens up (brass); the same for neither.
    opening_hz: f32,
    /// How long the low-pass takes to get most of the way down to
    /// `cutoff_hz` (and an FM wave's bend to ease).
    closing_s: f32,
    /// How much of a sine at the note's pitch is added under the wave: the
    /// weight of a low note, which the filter cannot give.
    sine: f32,
    /// How far the pitch wavers either way, as a share of it; 0 for none.
    vibrato: f32,
    /// How much breath (noise, through the low-pass) is in it; 0 for none.
    breath: f32,
}

impl Patch {
    /// A patch with these numbers and neither a sine under it, nor vibrato, nor breath.
    const fn plain(
        wave: Wave,
        gain: f32,
        (attack_s, decay_s, sustain, release_s): (f32, f32, f32, f32),
        (cutoff_hz, opening_hz, closing_s): (f32, f32, f32),
    ) -> Patch {
        Patch {
            wave,
            gain,
            attack_s,
            decay_s,
            sustain,
            release_s,
            cutoff_hz,
            opening_hz,
            closing_s,
            sine: 0.0,
            vibrato: 0.0,
            breath: 0.0,
        }
    }
}

/// The synth: a bright saw, held.
pub const SYNTH: Patch = Patch::plain(Wave::Saw, 0.2, (0.005, 0.12, 0.7, 0.08), (2_500.0, 2_500.0, 1.0));

/// The bass: a saw that opens with a pluck and settles round, over a sine
/// at the note's pitch, so that it is as strong on its lowest notes.
pub const BASS: Patch = Patch {
    sine: 0.9,
    ..Patch::plain(Wave::Saw, 0.24, (0.004, 0.25, 0.8, 0.06), (220.0, 1_600.0, 0.09))
};

/// The sub bass: very nearly a sine, a long boom that dies away even while held.
pub const SUB_BASS: Patch = Patch::plain(
    Wave::Fm { depth: 0.35, ratio: 1.0 },
    0.3,
    (0.004, 1.6, 0.0, 0.4),
    (1_200.0, 1_200.0, 0.3),
);

/// The electric piano: a sine bent brighter the harder it is struck, with
/// a bite as it starts; it rings on and fades while it is held.
pub const ELECTRIC_PIANO: Patch = Patch::plain(
    Wave::Fm { depth: 2.4, ratio: 1.0 },
    0.26,
    (0.003, 1.6, 0.1, 0.15),
    (6_000.0, 6_000.0, 0.2),
);

/// The organ: stacked sines, on at once and off at once, steady between.
pub const ORGAN: Patch = Patch::plain(
    Wave::Sines { levels: [1.0, 0.7, 0.45, 0.3, 0.15] },
    0.11,
    (0.004, 0.05, 1.0, 0.02),
    (8_000.0, 8_000.0, 1.0),
);

/// The bell: a sine bent by one two octaves above it, struck and left to ring.
pub const BELL: Patch = Patch::plain(
    Wave::Fm { depth: 3.0, ratio: 4.0 },
    0.22,
    (0.001, 2.2, 0.0, 0.5),
    (9_000.0, 9_000.0, 0.6),
);

/// The warm pad: two saws a little apart, slow to come in and slow to go.
pub const WARM_PAD: Patch = Patch::plain(
    Wave::TwoSaws { apart: 0.004 },
    0.2,
    (0.35, 0.5, 0.85, 0.7),
    (1_400.0, 1_400.0, 1.0),
);

/// The strings: two saws further apart, brighter than the pad and quicker to come in.
pub const STRINGS: Patch = Patch::plain(
    Wave::TwoSaws { apart: 0.006 },
    0.17,
    (0.09, 0.3, 0.9, 0.3),
    (4_800.0, 4_800.0, 1.0),
);

/// The pluck: a saw that opens bright, closes fast and is gone, however
/// long the note is held.
pub const PLUCK: Patch = Patch::plain(Wave::Saw, 0.3, (0.002, 0.5, 0.0, 0.08), (500.0, 6_000.0, 0.07));

/// The lead: a square, bright and held.
pub const LEAD: Patch = Patch::plain(
    Wave::Pulse { width: 0.5 },
    0.16,
    (0.005, 0.1, 0.85, 0.1),
    (5_000.0, 5_000.0, 1.0),
);

/// The brass: a saw whose low-pass swells open as the note starts.
pub const BRASS: Patch = Patch::plain(Wave::Saw, 0.21, (0.04, 0.2, 0.85, 0.1), (4_200.0, 250.0, 0.09));

/// The flute: very nearly a sine, with breath in it and a waver.
pub const FLUTE: Patch = Patch {
    vibrato: 0.004,
    breath: 0.5,
    ..Patch::plain(Wave::Fm { depth: 0.5, ratio: 1.0 }, 0.24, (0.05, 0.2, 0.85, 0.1), (2_600.0, 2_600.0, 0.3))
};

/// A sax whose low-pass settles at `cutoff_hz`: a narrow pulse (a reed),
/// swelling open, with breath in it and a waver. The bigger the sax, the
/// lower that is, and the more breath goes in for as much to come through.
const fn sax(cutoff_hz: f32, gain: f32, breath: f32) -> Patch {
    Patch {
        vibrato: 0.005,
        breath,
        ..Patch::plain(Wave::Pulse { width: 0.28 }, gain, (0.025, 0.2, 0.85, 0.09), (cutoff_hz, 350.0, 0.04))
    }
}

/// The alto sax: the bright one.
pub const ALTO_SAX: Patch = sax(3_200.0, 0.15, 0.6);
/// The tenor sax: rounder.
pub const TENOR_SAX: Patch = sax(1_800.0, 0.16, 0.8);
/// The baritone sax: dark.
pub const BARITONE_SAX: Patch = sax(950.0, 0.18, 1.2);

/// What names a note to the engine, whatever the tempo: a sounding voice is
/// matched to the music by this. (Ticks, not frames, so the name survives a
/// change of tempo.)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteKey {
    /// The track the note is on (its id in the project), so that two tracks
    /// playing the same note at the same moment are two notes.
    pub track: u32,
    pub pitch: u8,
    /// Where the note starts in musical time.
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

#[derive(Clone, Copy)]
struct Voice {
    stage: Stage,
    /// The note this voice plays.
    key: NoteKey,
    /// Which of the levels handed to `next_sample` is its track's.
    level_slot: usize,
    /// The level it dies away at, once its track is gone and has no slot:
    /// the one its track was playing at when it went.
    last_level: Option<f32>,
    /// Frame at which the note's gate closes (it then releases).
    end_frame: u64,
    /// Oscillator phase in 0..1 and per-sample increment.
    phase: f32,
    phase_step: f32,
    /// The same for the second of two saws, or for the sine that bends an FM wave.
    second_phase: f32,
    second_step: f32,
    /// Where the waver of its vibrato is in its cycle (0 to 1), and how much of the waver has come in (0 to 1).
    waver_phase: f32,
    wavering: f32,
    /// Where its breath's noise has got to: a number that makes the next.
    noise: u32,
    /// The most an FM wave is bent on this note: the patch's depth, or less on a high note.
    fm_depth: f32,
    velocity_gain: f32,
    env: f32,
    lowpass: f32,
    /// The sound it plays, and that sound's numbers at this sample rate.
    patch: Patch,
    attack_step: f32,
    decay_step: f32,
    release_step: f32,
    /// The low-pass's coefficient once settled, and how far above that it
    /// is as the note starts.
    lowpass_coeff: f32,
    lowpass_opening: f32,
    /// How much of the note's start is left in it: 1 as it starts, falling
    /// to nothing by `closing` each sample. The low-pass and an FM wave's
    /// bend follow it.
    opened: f32,
    closing: f32,
}

impl Voice {
    fn is_held(&self) -> bool {
        !matches!(self.stage, Stage::Idle | Stage::Release)
    }

    fn tune(&mut self, pitch: u8, patch: Patch, sample_rate: f32) {
        let sr = sample_rate;
        let freq = 440.0 * 2f32.powf((pitch as f32 - 69.0) / 12.0);
        let (first, second) = match patch.wave {
            Wave::TwoSaws { apart } => (1.0 - apart, 1.0 + apart),
            Wave::Fm { ratio, .. } => (1.0, ratio),
            Wave::Saw | Wave::Pulse { .. } | Wave::Sines { .. } => (1.0, 0.0),
        };
        self.phase_step = freq * first / sr;
        self.second_step = freq * second / sr;
        self.fm_depth = match patch.wave {
            Wave::Fm { depth, ratio } => depth.min(((FM_REACH * sr / freq - 1.0) / ratio - 1.0).max(0.0)),
            Wave::Saw | Wave::TwoSaws { .. } | Wave::Pulse { .. } | Wave::Sines { .. } => 0.0,
        };
    }

    fn strike(&mut self, key: NoteKey, patch: Patch, velocity: u8, sample_rate: f32) {
        let sr = sample_rate;
        let cutoff_coeff = lowpass_coeff_at(patch.cutoff_hz, sr);
        self.stage = Stage::Attack;
        self.env = 0.0;
        self.lowpass = 0.0;
        self.noise = breath_seed(key);
        self.velocity_gain = velocity as f32 / 127.0;
        self.patch = patch;
        self.attack_step = 1.0 / (patch.attack_s * sr);
        self.decay_step = (1.0 - patch.sustain) / (patch.decay_s * sr);
        self.release_step = 1.0 / (patch.release_s * sr);
        self.lowpass_coeff = cutoff_coeff;
        self.lowpass_opening = lowpass_coeff_at(patch.opening_hz, sr) - cutoff_coeff;
        self.opened = 1.0;
        self.closing = (-1.0 / (patch.closing_s * sr)).exp();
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
        let sine = sine_under_the_saw(self.phase, self.patch.sine);
        advance(&mut self.phase, step);
        self.next_lowpass(raw);
        let level = self.last_level.unwrap_or(levels[self.level_slot]);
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
                let (env, sustain) = (self.env - self.decay_step, self.patch.sustain);
                Some(if env <= sustain { (Stage::Sustain, sustain) } else { (Stage::Decay, env) })
            }
            Stage::Sustain => Some((Stage::Sustain, self.env)),
            Stage::Release => {
                let env = self.env - self.release_step;
                if env <= 0.0 { None } else { Some((Stage::Release, env)) }
            }
        }
    }

    fn next_vibrato_ratio(&mut self, sample_rate: f32) -> f32 {
        if self.patch.vibrato > 0.0 {
            advance(&mut self.waver_phase, VIBRATO_HZ / sample_rate);
            self.wavering = (self.wavering + 1.0 / (VIBRATO_IN_S * sample_rate)).min(1.0);
            1.0 + self.patch.vibrato * self.wavering * (TAU * self.waver_phase).sin()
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
        self.fm_depth * self.velocity_gain * (FM_SETTLED + (1.0 - FM_SETTLED) * self.opened)
    }

    fn with_breath(&mut self, wave: f32) -> f32 {
        if self.patch.breath > 0.0 {
            wave + self.patch.breath * white(&mut self.noise)
        } else {
            wave
        }
    }

    fn next_lowpass(&mut self, raw: f32) {
        self.lowpass += (self.lowpass_coeff + self.lowpass_opening * self.opened) * (raw - self.lowpass);
        self.opened = opened_after(self.opened, self.closing);
    }

    const IDLE: Voice = Voice {
        stage: Stage::Idle,
        key: NoteKey {
            track: 0,
            pitch: 0,
            start_tick: 0,
        },
        level_slot: 0,
        last_level: None,
        end_frame: 0,
        phase: 0.0,
        phase_step: 0.0,
        second_phase: 0.0,
        second_step: 0.0,
        waver_phase: 0.0,
        wavering: 0.0,
        noise: 1,
        fm_depth: 0.0,
        velocity_gain: 0.0,
        env: 0.0,
        lowpass: 0.0,
        patch: SYNTH,
        attack_step: 0.0,
        decay_step: 0.0,
        release_step: 0.0,
        lowpass_coeff: 0.0,
        lowpass_opening: 0.0,
        opened: 0.0,
        closing: 0.0,
    };
}

pub struct PolySynth {
    voices: [Voice; VOICES],
    sample_rate: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Missed {
    FadedOutWhileHeld,
    DyingAway,
    Held,
}

impl Voice {
    fn how_missed(&self) -> Missed {
        if self.stage == Stage::Sustain && self.env <= 0.0 {
            Missed::FadedOutWhileHeld
        } else if !self.is_held() {
            Missed::DyingAway
        } else {
            Missed::Held
        }
    }
}

fn missed_least(voices: &[Voice; VOICES]) -> usize {
    (0..VOICES)
        .min_by(|&a, &b| {
            let (a, b) = (&voices[a], &voices[b]);
            a.how_missed().cmp(&b.how_missed()).then(a.env.total_cmp(&b.env))
        })
        .unwrap_or(0)
}

impl PolySynth {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            voices: [Voice::IDLE; VOICES],
            sample_rate: sample_rate as f32,
        }
    }

    /// Start the note `key` in the sound `patch`, heard at its track's level
    /// (the one at `level_slot`); it releases once the frame counter reaches
    /// `end_frame`.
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

    /// Whether the note `key` is held (sounding and not yet releasing) in the sound `patch`.
    pub fn holds(&self, key: NoteKey, patch: Patch) -> bool {
        self.voices.iter().any(|v| v.is_held() && v.key == key && v.patch == patch)
    }

    /// Bring the voices into line with new music. `place_of(key)` is where
    /// that note now ends, which level slot its track now has and the sound
    /// it is now played in, or `None` if it is no longer there. A held note
    /// that is gone, or is now in another sound, is released; one that
    /// stays takes its new end.
    ///
    /// A note that is dying away keeps to its own track's level:
    /// `slot_of(track)` is that track's slot now, or `None` if the track is
    /// gone too, in which case the note dies away at the level its track had
    /// (`levels_before`, by the slots as they were), not at whatever track
    /// has taken its slot.
    pub fn retain(
        &mut self,
        place_of: impl Fn(NoteKey) -> Option<(u64, usize, Patch)>,
        slot_of: impl Fn(u32) -> Option<usize>,
        levels_before: &[f32],
    ) {
        for v in self.voices.iter_mut().filter(|v| v.stage != Stage::Idle) {
            match place_of(v.key).filter(|(_, _, patch)| v.is_held() && *patch == v.patch) {
                Some((end_frame, level_slot, _)) => {
                    v.end_frame = end_frame;
                    v.level_slot = level_slot;
                }
                None => {
                    v.stage = Stage::Release;
                    match slot_of(v.key.track) {
                        Some(level_slot) => v.level_slot = level_slot,
                        // Once it has a level of its own, it keeps that one.
                        None => v.last_level = v.last_level.or(Some(levels_before[v.level_slot])),
                    }
                }
            }
        }
    }

    /// Release every sounding voice (e.g. at a loop wrap).
    pub fn release_all(&mut self) {
        for v in self.voices.iter_mut().filter(|v| v.stage != Stage::Idle) {
            v.stage = Stage::Release;
        }
    }

    /// Silence everything immediately.
    pub fn reset(&mut self) {
        self.voices = [Voice::IDLE; VOICES];
    }

    /// One mono sample; `frame` drives note-off timing, and each voice is
    /// heard at its track's level in `levels`.
    pub fn next_sample(&mut self, frame: u64, levels: &[f32]) -> f32 {
        let sample_rate = self.sample_rate;
        self.voices
            .iter_mut()
            .fold(0.0, |mix, voice| mix + voice.next_sample(frame, levels, sample_rate))
    }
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

fn opened_after(opened: f32, closing: f32) -> f32 {
    if opened > SETTLED { opened * closing } else { 0.0 }
}

fn breath_seed(key: NoteKey) -> u32 {
    ((key.start_tick as u32).wrapping_mul(2_654_435_761) ^ (u32::from(key.pitch) << 8) ^ (key.track << 16)) | NEVER_ZERO
}

const NEVER_ZERO: u32 = 1;

fn lowpass_coeff_at(hz: f32, sample_rate: f32) -> f32 {
    1.0 - (-TAU * hz / sample_rate).exp()
}

/// The next sample of white noise, -1 to 1, from where `state` has got to (never 0).
fn white(state: &mut u32) -> f32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    *state as f32 / (u32::MAX as f32 / 2.0) - 1.0
}

/// Move an oscillator's `phase` (0 to 1) on by `step`, round to 0 again past 1.
fn advance(phase: &mut f32, step: f32) {
    *phase += step;
    if *phase >= 1.0 {
        *phase -= 1.0;
    }
}

/// Saw in -1..1 with a polyBLEP correction at the wrap to reduce aliasing.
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
            patch: Patch { sustain: 0.5, ..SYNTH },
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
        assert_eq!(opened_after(1.0, 0.5), 0.5);
        assert_eq!(opened_after(2.0 * SETTLED, 0.5), SETTLED);
        assert_eq!(opened_after(SETTLED, 0.5), 0.0);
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
}
