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
    /// A square: odd harmonics only, hollow.
    Square,
    /// A sine bent by another at the same pitch (FM), by up to `depth` for
    /// a note struck as hard as can be: the harder, the brighter. The
    /// bend is at its most as the note starts and eases to `FM_SETTLED` of
    /// that, by the patch's `closing_s`.
    Fm { depth: f32 },
}

/// How much of an FM wave's bend is left once the note has settled.
const FM_SETTLED: f32 = 0.3;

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
    /// pluck, which opens bright and closes; the same for none.
    opening_hz: f32,
    /// How long the low-pass takes to get most of the way down to
    /// `cutoff_hz` (and an FM wave's bend to ease).
    closing_s: f32,
    /// How much of a sine at the note's pitch is added under the wave: the
    /// weight of a low note, which the filter cannot give.
    sine: f32,
}

/// The synth: a bright saw, held.
pub const SYNTH: Patch = Patch {
    wave: Wave::Saw,
    gain: 0.2,
    attack_s: 0.005,
    decay_s: 0.12,
    sustain: 0.7,
    release_s: 0.08,
    cutoff_hz: 2_500.0,
    opening_hz: 2_500.0,
    closing_s: 1.0,
    sine: 0.0,
};

/// The bass: a saw that opens with a pluck and settles round, over a sine
/// at the note's pitch, so that it is as strong on its lowest notes.
pub const BASS: Patch = Patch {
    wave: Wave::Saw,
    gain: 0.24,
    attack_s: 0.004,
    decay_s: 0.25,
    sustain: 0.8,
    release_s: 0.06,
    cutoff_hz: 220.0,
    opening_hz: 1_600.0,
    closing_s: 0.09,
    sine: 0.9,
};

/// The electric piano: a sine bent brighter the harder it is struck, with
/// a bite as it starts; it rings on and fades while it is held.
pub const ELECTRIC_PIANO: Patch = Patch {
    wave: Wave::Fm { depth: 2.4 },
    gain: 0.26,
    attack_s: 0.003,
    decay_s: 1.6,
    sustain: 0.1,
    release_s: 0.15,
    cutoff_hz: 6_000.0,
    opening_hz: 6_000.0,
    closing_s: 0.2,
    sine: 0.0,
};

/// The warm pad: two saws a little apart, slow to come in and slow to go.
pub const WARM_PAD: Patch = Patch {
    wave: Wave::TwoSaws { apart: 0.004 },
    gain: 0.2,
    attack_s: 0.35,
    decay_s: 0.5,
    sustain: 0.85,
    release_s: 0.7,
    cutoff_hz: 1_400.0,
    opening_hz: 1_400.0,
    closing_s: 1.0,
    sine: 0.0,
};

/// The pluck: a saw that opens bright, closes fast and is gone, however
/// long the note is held.
pub const PLUCK: Patch = Patch {
    wave: Wave::Saw,
    gain: 0.3,
    attack_s: 0.002,
    decay_s: 0.5,
    sustain: 0.0,
    release_s: 0.08,
    cutoff_hz: 500.0,
    opening_hz: 6_000.0,
    closing_s: 0.07,
    sine: 0.0,
};

/// The lead: a square, bright and held.
pub const LEAD: Patch = Patch {
    wave: Wave::Square,
    gain: 0.16,
    attack_s: 0.005,
    decay_s: 0.1,
    sustain: 0.85,
    release_s: 0.1,
    cutoff_hz: 5_000.0,
    opening_hz: 5_000.0,
    closing_s: 1.0,
    sine: 0.0,
};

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

#[derive(Clone, Copy, PartialEq)]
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
    /// The same for the second of two saws.
    second_phase: f32,
    second_step: f32,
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
            // When all are busy, steal one that would be missed least: first
            // a held note that has faded to nothing (a pluck, long after its
            // start), then the quietest of those dying away, and only then
            // the quietest of the rest. (A note just started is the quietest
            // there is, and is not the one to lose.)
            .unwrap_or_else(|| {
                let missed = |v: &Voice| {
                    let faded_out = v.stage == Stage::Sustain && v.env <= 0.0;
                    let rank = if faded_out { 0 } else if !v.is_held() { 1 } else { 2 };
                    (rank, v.env)
                };
                (0..VOICES)
                    .min_by(|&a, &b| {
                        let (a, b) = (missed(&self.voices[a]), missed(&self.voices[b]));
                        a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
                    })
                    .unwrap_or(0)
            });
        let freq = 440.0 * 2f32.powf((key.pitch as f32 - 69.0) / 12.0);
        // Two saws sit either side of the pitch; any other wave is on it.
        let apart = match patch.wave {
            Wave::TwoSaws { apart } => apart,
            Wave::Saw | Wave::Square | Wave::Fm { .. } => 0.0,
        };
        let sr = self.sample_rate;
        let coeff_at = |hz: f32| 1.0 - (-TAU * hz / sr).exp();
        let lowpass_coeff = coeff_at(patch.cutoff_hz);
        self.voices[slot] = Voice {
            stage: Stage::Attack,
            key,
            level_slot,
            last_level: None,
            end_frame,
            phase: 0.0,
            phase_step: freq * (1.0 - apart) / sr,
            second_phase: 0.0,
            second_step: freq * (1.0 + apart) / sr,
            velocity_gain: velocity as f32 / 127.0,
            env: 0.0,
            lowpass: 0.0,
            patch,
            attack_step: 1.0 / (patch.attack_s * sr),
            decay_step: (1.0 - patch.sustain) / (patch.decay_s * sr),
            release_step: 1.0 / (patch.release_s * sr),
            lowpass_coeff,
            lowpass_opening: coeff_at(patch.opening_hz) - lowpass_coeff,
            opened: 1.0,
            closing: (-1.0 / (patch.closing_s * sr)).exp(),
        };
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
        let mut mix = 0.0;
        for v in self.voices.iter_mut() {
            if v.stage == Stage::Idle {
                continue;
            }
            if frame >= v.end_frame && v.stage != Stage::Release {
                v.stage = Stage::Release;
            }
            match v.stage {
                Stage::Attack => {
                    v.env += v.attack_step;
                    if v.env >= 1.0 {
                        v.env = 1.0;
                        v.stage = Stage::Decay;
                    }
                }
                Stage::Decay => {
                    v.env -= v.decay_step;
                    if v.env <= v.patch.sustain {
                        v.env = v.patch.sustain;
                        v.stage = Stage::Sustain;
                    }
                }
                Stage::Sustain => {}
                Stage::Release => {
                    v.env -= v.release_step;
                    if v.env <= 0.0 {
                        *v = Voice::IDLE;
                        continue;
                    }
                }
                Stage::Idle => unreachable!(),
            }

            let raw = match v.patch.wave {
                Wave::Saw => poly_blep_saw(v.phase, v.phase_step),
                Wave::TwoSaws { .. } => {
                    let second = poly_blep_saw(v.second_phase, v.second_step);
                    advance(&mut v.second_phase, v.second_step);
                    0.5 * (poly_blep_saw(v.phase, v.phase_step) + second)
                }
                // A saw less the same saw half a cycle on is a square.
                Wave::Square => {
                    let half_on = if v.phase < 0.5 { v.phase + 0.5 } else { v.phase - 0.5 };
                    poly_blep_saw(v.phase, v.phase_step) - poly_blep_saw(half_on, v.phase_step)
                }
                Wave::Fm { depth } => {
                    let bend = depth * v.velocity_gain * (FM_SETTLED + (1.0 - FM_SETTLED) * v.opened);
                    let turn = TAU * v.phase;
                    (turn + bend * turn.sin()).sin()
                }
            };
            // The saw is at -1 at phase 0 and rises: a sine that falls from 0 there lies under it.
            let sine = if v.patch.sine > 0.0 { -(TAU * v.phase).sin() * v.patch.sine } else { 0.0 };
            advance(&mut v.phase, v.phase_step);
            v.lowpass += (v.lowpass_coeff + v.lowpass_opening * v.opened) * (raw - v.lowpass);
            // Settled, once it is as good as settled: left to fall for ever it would become too small a number to work with quickly.
            v.opened = if v.opened > SETTLED { v.opened * v.closing } else { 0.0 };
            let level = v.last_level.unwrap_or(levels[v.level_slot]);
            mix += (v.lowpass + sine) * v.env * v.velocity_gain * level * v.patch.gain;
        }
        mix
    }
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
