//! A small polyphonic synth: band-limited saw → one-pole low-pass → ADSR.
//! Fixed voice pool, so playing notes never allocates on the audio thread.

use std::f32::consts::TAU;

const VOICES: usize = 16;

/// What makes one of the synth's sounds that sound: its envelope, its
/// filter and how loud it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Patch {
    /// How loud a voice at full level is.
    gain: f32,
    attack_s: f32,
    decay_s: f32,
    /// The level a held note settles at, 0 to 1.
    sustain: f32,
    release_s: f32,
    /// Where the low-pass starts to take the top off.
    cutoff_hz: f32,
}

/// The synth: a bright saw, held.
pub const SYNTH: Patch = Patch {
    gain: 0.2,
    attack_s: 0.005,
    decay_s: 0.12,
    sustain: 0.7,
    release_s: 0.08,
    cutoff_hz: 2_500.0,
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
    velocity_gain: f32,
    env: f32,
    lowpass: f32,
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
        velocity_gain: 0.0,
        env: 0.0,
        lowpass: 0.0,
    };
}

pub struct PolySynth {
    voices: [Voice; VOICES],
    patch: Patch,
    attack_step: f32,
    decay_step: f32,
    release_step: f32,
    lowpass_coeff: f32,
    sample_rate: f32,
}

impl PolySynth {
    pub fn new(sample_rate: u32) -> Self {
        let sr = sample_rate as f32;
        let patch = SYNTH;
        Self {
            voices: [Voice::IDLE; VOICES],
            patch,
            attack_step: 1.0 / (patch.attack_s * sr),
            decay_step: (1.0 - patch.sustain) / (patch.decay_s * sr),
            release_step: 1.0 / (patch.release_s * sr),
            lowpass_coeff: 1.0 - (-TAU * patch.cutoff_hz / sr).exp(),
            sample_rate: sr,
        }
    }

    /// Start the note `key`, heard at its track's level (the one at
    /// `level_slot`); it releases once the frame counter reaches `end_frame`.
    pub fn note_on(&mut self, key: NoteKey, level_slot: usize, velocity: u8, end_frame: u64) {
        let slot = self
            .voices
            .iter()
            .position(|v| v.stage == Stage::Idle)
            // Steal the quietest voice when all are busy.
            .unwrap_or_else(|| {
                (0..VOICES)
                    .min_by(|&a, &b| self.voices[a].env.total_cmp(&self.voices[b].env))
                    .unwrap_or(0)
            });
        let freq = 440.0 * 2f32.powf((key.pitch as f32 - 69.0) / 12.0);
        self.voices[slot] = Voice {
            stage: Stage::Attack,
            key,
            level_slot,
            last_level: None,
            end_frame,
            phase: 0.0,
            phase_step: freq / self.sample_rate,
            velocity_gain: velocity as f32 / 127.0,
            env: 0.0,
            lowpass: 0.0,
        };
    }

    /// Whether the note `key` is held (sounding and not yet releasing).
    pub fn holds(&self, key: NoteKey) -> bool {
        self.voices.iter().any(|v| v.is_held() && v.key == key)
    }

    /// Bring the voices into line with new music. `place_of(key)` is where
    /// that note now ends and which level slot its track now has, or `None`
    /// if it is no longer there. A held note that is gone is released; one
    /// that stays takes its new end.
    ///
    /// A note that is dying away keeps to its own track's level:
    /// `slot_of(track)` is that track's slot now, or `None` if the track is
    /// gone too, in which case the note dies away at the level its track had
    /// (`levels_before`, by the slots as they were), not at whatever track
    /// has taken its slot.
    pub fn retain(
        &mut self,
        place_of: impl Fn(NoteKey) -> Option<(u64, usize)>,
        slot_of: impl Fn(u32) -> Option<usize>,
        levels_before: &[f32],
    ) {
        for v in self.voices.iter_mut().filter(|v| v.stage != Stage::Idle) {
            match place_of(v.key).filter(|_| v.is_held()) {
                Some((end_frame, level_slot)) => {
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
                    v.env += self.attack_step;
                    if v.env >= 1.0 {
                        v.env = 1.0;
                        v.stage = Stage::Decay;
                    }
                }
                Stage::Decay => {
                    v.env -= self.decay_step;
                    if v.env <= self.patch.sustain {
                        v.env = self.patch.sustain;
                        v.stage = Stage::Sustain;
                    }
                }
                Stage::Sustain => {}
                Stage::Release => {
                    v.env -= self.release_step;
                    if v.env <= 0.0 {
                        *v = Voice::IDLE;
                        continue;
                    }
                }
                Stage::Idle => unreachable!(),
            }

            let raw = poly_blep_saw(v.phase, v.phase_step);
            v.phase += v.phase_step;
            if v.phase >= 1.0 {
                v.phase -= 1.0;
            }
            v.lowpass += self.lowpass_coeff * (raw - v.lowpass);
            mix += v.lowpass * v.env * v.velocity_gain * v.last_level.unwrap_or(levels[v.level_slot]);
        }
        mix * self.patch.gain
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
