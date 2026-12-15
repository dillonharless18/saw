use std::time::Duration;

const LEAST: Duration = Duration::from_millis(1);
const SHARE_OF_THE_RUN: f64 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deadline {
    HalfTheCallback,
    Fixed(Duration),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InACallback {
    pub frames: usize,
    pub elapsed: Duration,
}

impl Deadline {
    pub fn for_run(self, frames: usize, sample_rate: u32) -> Duration {
        match self {
            Deadline::Fixed(deadline) => deadline,
            Deadline::HalfTheCallback if sample_rate == 0 => LEAST,
            Deadline::HalfTheCallback => Duration::from_secs_f64(frames as f64 / f64::from(sample_rate) * SHARE_OF_THE_RUN).max(LEAST),
        }
    }

    pub fn left_for_a_run(self, frames: usize, sample_rate: u32, callback: Option<InACallback>) -> Option<Duration> {
        let for_the_run = self.for_run(frames, sample_rate);
        match (self, callback) {
            (Deadline::HalfTheCallback, Some(callback)) => {
                let left = self.for_run(callback.frames, sample_rate).saturating_sub(callback.elapsed);
                (!left.is_zero()).then(|| left.min(for_the_run))
            }
            _ => Some(for_the_run),
        }
    }
}
