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
        (self.a_tick_at_or_before(frame)..=u64::MAX).find(|&tick| self.frame_at(tick) > frame).map_or(u64::MAX, |first_tick_after| first_tick_after - 1)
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

#[cfg(test)]
mod tests {
    use super::FrameClock;

    #[test]
    fn a_frame_past_every_tick_is_at_the_last_tick() {
        assert_eq!(FrameClock::new(20.0, 1).tick_at(u64::MAX), u64::MAX);
        assert_eq!(FrameClock::new(300.0, 768_000).tick_at(u64::MAX), u64::MAX);
    }

    #[test]
    fn a_frame_is_at_the_last_tick_that_starts_at_or_before_it() {
        let clock = FrameClock::new(120.0, 48_000);
        assert_eq!(clock.tick_at(0), 0);
        assert_eq!(clock.tick_at(clock.frame_at(960) - 1), 959);
        assert_eq!(clock.tick_at(clock.frame_at(960)), 960);
    }
}
