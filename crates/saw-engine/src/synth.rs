//! A small polyphonic synth: band-limited saw → one-pole low-pass → ADSR.
//! Fixed voice pool, so playing notes never allocates on the audio thread.

use std::f32::consts::TAU;

const VOICES: usize = 16;
const OUTPUT_GAIN: f32 = 0.2;
const ATTACK_S: f32 = 0.005;
const DECAY_S: f32 = 0.12;
const SUSTAIN: f32 = 0.7;
const RELEASE_S: f32 = 0.08;
const CUTOFF_HZ: f32 = 2_500.0;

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
    const IDLE: Voice = Voice {
        stage: Stage::Idle,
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
    attack_step: f32,
    decay_step: f32,
    release_step: f32,
    lowpass_coeff: f32,
    sample_rate: f32,
}

impl PolySynth {
    pub fn new(sample_rate: u32) -> Self {
        let sr = sample_rate as f32;
        Self {
            voices: [Voice::IDLE; VOICES],
            attack_step: 1.0 / (ATTACK_S * sr),
            decay_step: (1.0 - SUSTAIN) / (DECAY_S * sr),
            release_step: 1.0 / (RELEASE_S * sr),
            lowpass_coeff: 1.0 - (-TAU * CUTOFF_HZ / sr).exp(),
            sample_rate: sr,
        }
    }

    /// Start a note that releases once the frame counter reaches `end_frame`.
    pub fn note_on(&mut self, pitch: u8, velocity: u8, end_frame: u64) {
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
        let freq = 440.0 * 2f32.powf((pitch as f32 - 69.0) / 12.0);
        self.voices[slot] = Voice {
            stage: Stage::Attack,
            end_frame,
            phase: 0.0,
            phase_step: freq / self.sample_rate,
            velocity_gain: velocity as f32 / 127.0,
            env: 0.0,
            lowpass: 0.0,
        };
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

    /// One mono sample; `frame` drives note-off timing.
    pub fn next_sample(&mut self, frame: u64) -> f32 {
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
                    if v.env <= SUSTAIN {
                        v.env = SUSTAIN;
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
            mix += v.lowpass * v.env * v.velocity_gain;
        }
        mix * OUTPUT_GAIN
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
