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
        let first_tick_after = (self.a_tick_not_after(frame)..)
            .find(|&tick| self.frame_at(tick) > frame)
            .expect("ticks run on past any frame");
        first_tick_after - 1
    }

    fn a_tick_not_after(&self, frame: u64) -> u64 {
        let near = (frame as f64 / self.frames_per_tick()).floor() as u64;
        near.saturating_sub(1)
    }
}
