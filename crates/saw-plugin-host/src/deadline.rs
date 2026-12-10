use std::time::Duration;

const LEAST: Duration = Duration::from_millis(1);
const SHARE_OF_THE_RUN: f64 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deadline {
    HalfTheRun,
    Fixed(Duration),
}

impl Deadline {
    pub fn for_run(self, frames: usize, sample_rate: u32) -> Duration {
        match self {
            Deadline::Fixed(deadline) => deadline,
            Deadline::HalfTheRun if sample_rate == 0 => LEAST,
            Deadline::HalfTheRun => Duration::from_secs_f64(frames as f64 / f64::from(sample_rate) * SHARE_OF_THE_RUN).max(LEAST),
        }
    }
}
