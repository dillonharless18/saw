//! SAW audio engine: transport, scheduling, instruments and rendering.
//! The audio thread never locks, allocates or touches the project model.

use std::f32::consts::TAU;

use rtrb::{Consumer, Producer, RingBuffer};

const COMMAND_QUEUE_CAPACITY: usize = 256;
const TEST_TONE_HZ: f32 = 440.0;
const TEST_TONE_GAIN: f32 = 0.2;
/// Start/stop fade length; long enough to avoid clicks, short enough to feel instant.
const FADE_SECONDS: f32 = 0.02;

/// Commands sent from the UI side to the audio thread.
enum Command {
    Play,
    Stop,
}

/// Held by the UI side; sends commands to the audio thread.
pub struct EngineHandle {
    commands: Producer<Command>,
    /// The transport state this handle last requested.
    playing: bool,
}

/// Owned by the audio thread; renders one block per driver callback.
pub struct AudioProcessor {
    commands: Consumer<Command>,
    sample_rate: f32,
    playing: bool,
    phase: f32,
    /// Current fade gain in 0..=1, ramping toward 1 while playing and 0 when stopped.
    gain: f32,
    gain_step: f32,
}

/// Create a connected handle/processor pair for the given sample rate.
pub fn create_engine(sample_rate: u32) -> (EngineHandle, AudioProcessor) {
    let (producer, consumer) = RingBuffer::new(COMMAND_QUEUE_CAPACITY);
    (
        EngineHandle {
            commands: producer,
            playing: false,
        },
        AudioProcessor {
            commands: consumer,
            sample_rate: sample_rate as f32,
            playing: false,
            phase: 0.0,
            gain: 0.0,
            gain_step: 1.0 / (FADE_SECONDS * sample_rate as f32),
        },
    )
}

impl EngineHandle {
    pub fn play(&mut self) {
        self.playing = true;
        self.send(Command::Play);
    }

    pub fn stop(&mut self) {
        self.playing = false;
        self.send(Command::Stop);
    }

    /// Start if stopped, stop if playing; returns whether it is now playing.
    pub fn toggle(&mut self) -> bool {
        if self.playing {
            self.stop();
        } else {
            self.play();
        }
        self.playing
    }

    fn send(&mut self, command: Command) {
        // A full queue means the audio thread has stalled; dropping a
        // transport command is preferable to blocking the UI.
        let _ = self.commands.push(command);
    }
}

impl AudioProcessor {
    /// Fill `out` (interleaved, `channels` per frame) with the next block.
    pub fn process(&mut self, out: &mut [f32], channels: usize) {
        self.apply_pending_commands();

        for frame in out.chunks_mut(channels) {
            self.advance_fade();
            let sample = if self.gain > 0.0 {
                self.next_tone_sample() * self.gain
            } else {
                0.0
            };
            frame.fill(sample);
        }
    }

    fn apply_pending_commands(&mut self) {
        while let Ok(command) = self.commands.pop() {
            match command {
                Command::Play => self.playing = true,
                Command::Stop => self.playing = false,
            }
        }
    }

    /// Move the fade gain one sample toward 1 (playing) or 0 (stopped).
    fn advance_fade(&mut self) {
        let target = if self.playing { 1.0 } else { 0.0 };
        if self.gain < target {
            self.gain = (self.gain + self.gain_step).min(target);
        } else if self.gain > target {
            self.gain = (self.gain - self.gain_step).max(target);
        }
    }

    /// The sound source: one sample of the test tone, before the fade.
    fn next_tone_sample(&mut self) -> f32 {
        let phase_step = TAU * TEST_TONE_HZ / self.sample_rate;
        let sample = self.phase.sin() * TEST_TONE_GAIN;
        self.phase = (self.phase + phase_step) % TAU;
        sample
    }
}

pub mod output;
