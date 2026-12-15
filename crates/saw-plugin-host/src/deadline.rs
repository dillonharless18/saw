use std::time::Duration;

const LEAST: Duration = Duration::from_millis(1);
const SHARE_OF_A_RUN: f64 = 0.5;
pub const SHARE_OF_A_CALLBACK: f64 = 0.75;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deadline {
    SharedInEachCallback,
    Fixed(Duration),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InACallback {
    pub frames: usize,
    pub elapsed: Duration,
}

fn share_of(frames: usize, sample_rate: u32, share: f64) -> Duration {
    if sample_rate == 0 {
        return LEAST;
    }
    Duration::from_secs_f64(frames as f64 / f64::from(sample_rate) * share).max(LEAST)
}

impl Deadline {
    pub fn for_run(self, frames: usize, sample_rate: u32) -> Duration {
        match self {
            Deadline::Fixed(deadline) => deadline,
            Deadline::SharedInEachCallback => share_of(frames, sample_rate, SHARE_OF_A_RUN),
        }
    }

    pub fn left_for_a_run(self, frames: usize, sample_rate: u32, callback: Option<InACallback>) -> Option<Duration> {
        let for_the_run = self.for_run(frames, sample_rate);
        match (self, callback) {
            (Deadline::SharedInEachCallback, Some(callback)) => {
                let left = share_of(callback.frames, sample_rate, SHARE_OF_A_CALLBACK).saturating_sub(callback.elapsed);
                (!left.is_zero()).then(|| left.min(for_the_run))
            }
            _ => Some(for_the_run),
        }
    }
}
