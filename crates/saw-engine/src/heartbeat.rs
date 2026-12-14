use std::time::{Duration, Instant};

pub const STALLED_AFTER: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Heartbeat {
    runs: u64,
    seen_at: Instant,
}

impl Heartbeat {
    pub(crate) fn first(runs: u64, now: Instant) -> Self {
        Heartbeat { runs, seen_at: now }
    }

    pub(crate) fn felt(self, runs: u64, now: Instant) -> Self {
        if runs == self.runs { self } else { Heartbeat { runs, seen_at: now } }
    }

    pub(crate) fn has_stalled(self, now: Instant) -> bool {
        now.saturating_duration_since(self.seen_at) >= STALLED_AFTER
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A_MOMENT: Duration = Duration::from_millis(10);

    #[test]
    fn an_audio_thread_that_ran_since_it_was_last_felt_has_not_stalled_however_long_ago_that_was() {
        let start = Instant::now();
        let long_after = start + STALLED_AFTER * 60;

        let felt = Heartbeat::first(7, start).felt(8, long_after);

        assert!(!felt.has_stalled(long_after + A_MOMENT));
    }

    #[test]
    fn an_audio_thread_that_has_not_run_for_the_stall_time_has_stalled() {
        let start = Instant::now();
        let felt = Heartbeat::first(7, start).felt(7, start + A_MOMENT);

        assert!(!felt.has_stalled(start + STALLED_AFTER - A_MOMENT));
        assert!(felt.has_stalled(start + STALLED_AFTER));
    }
}
