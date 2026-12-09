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

    pub fn has_frames(&self) -> bool {
        self.frames_per_tick() > 0.0
    }

    pub fn frame_at(&self, tick: u64) -> u64 {
        let seconds = tick as f64 / PPQ as f64 * 60.0 / self.tempo_bpm;
        (seconds * self.sample_rate as f64).round() as u64
    }

    pub fn tick_at(&self, frame: u64) -> u64 {
        if self.frame_at(u64::MAX) <= frame {
            return u64::MAX;
        }
        let first_tick_after = (self.a_tick_at_or_before(frame)..)
            .find(|&tick| self.frame_at(tick) > frame)
            .expect("a tick lies past the frame");
        first_tick_after - 1
    }

    pub fn carried_to(&self, now: FrameClock, frame: u64) -> u64 {
        if self.frames_per_tick() == now.frames_per_tick() {
            return frame;
        }
        let tick = self.tick_at(frame);
        let ticks_into_it = (frame - self.frame_at(tick)) as f64 / self.frames_per_tick();
        let frames_into_it = (ticks_into_it * now.frames_per_tick()).round() as u64;
        now.frame_at(tick) + frames_into_it.min(now.frames_in(tick) - 1)
    }

    fn frames_in(&self, tick: u64) -> u64 {
        self.frame_at(tick + 1) - self.frame_at(tick)
    }

    fn a_tick_at_or_before(&self, frame: u64) -> u64 {
        let near = (frame as f64 / self.frames_per_tick()).floor() as u64;
        near.saturating_sub(1)
    }
}
