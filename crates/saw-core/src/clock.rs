use crate::PPQ;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameClock {
    tempo_bpm: f64,
    sample_rate: u32,
}

impl FrameClock {
    pub fn new(tempo_bpm: f64, sample_rate: u32) -> Self {
        FrameClock { tempo_bpm, sample_rate }
    }

    pub fn frames_per_tick(&self) -> f64 {
        self.sample_rate as f64 * 60.0 / (self.tempo_bpm * PPQ as f64)
    }

    pub fn frame_at(&self, tick: u64) -> u64 {
        let seconds = tick as f64 / PPQ as f64 * 60.0 / self.tempo_bpm;
        (seconds * self.sample_rate as f64).round() as u64
    }

    pub fn tick_at(&self, frame: u64) -> u64 {
        let seconds = frame as f64 / self.sample_rate as f64;
        (seconds * self.tempo_bpm / 60.0 * PPQ as f64).floor() as u64
    }
}
