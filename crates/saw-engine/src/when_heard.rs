use std::sync::atomic::{AtomicU32, AtomicU64, Ordering, fence};

const NANOS_A_SECOND: i128 = 1_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Moment {
    nanos: u64,
}

impl Moment {
    pub const fn from_nanos(nanos: u64) -> Self {
        Self { nanos }
    }

    const fn nanos(self) -> u64 {
        self.nanos
    }

    pub fn after_samples(self, samples: u64, sample_rate: u32) -> Self {
        let later = i128::from(samples) * NANOS_A_SECOND / i128::from(sample_rate.max(1));
        Self { nanos: self.nanos.saturating_add(u64::try_from(later).unwrap_or(u64::MAX)) }
    }

    fn nanos_since(self, earlier: Moment) -> i128 {
        i128::from(self.nanos) - i128::from(earlier.nanos)
    }
}

impl From<cpal::StreamInstant> for Moment {
    fn from(instant: cpal::StreamInstant) -> Self {
        Self::from_nanos(u64::try_from(instant.as_nanos()).unwrap_or(u64::MAX))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputTimestamp {
    pub callback: Moment,
    pub playback: Moment,
}

impl OutputTimestamp {
    pub fn latency_frames(&self, sample_rate: u32) -> u64 {
        let frames = nanos_as_frames(self.playback.nanos_since(self.callback), sample_rate);
        u64::try_from(frames).unwrap_or(0)
    }

    pub fn heard_later_by(self, frames: u64, sample_rate: u32) -> Self {
        Self { playback: self.playback.after_samples(frames, sample_rate), ..self }
    }
}

impl From<cpal::OutputStreamTimestamp> for OutputTimestamp {
    fn from(timestamp: cpal::OutputStreamTimestamp) -> Self {
        Self { callback: timestamp.callback.into(), playback: timestamp.playback.into() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WhenHeard {
    pub at: Moment,
    pub frame: u64,
    pub sample_rate: u32,
}

impl WhenHeard {
    pub fn frame_at(&self, moment: Moment) -> i64 {
        let nanos = moment.nanos_since(self.at);
        let frames = nanos_as_frames(nanos, self.sample_rate);
        let frame = i128::from(self.frame) + frames;
        i64::try_from(frame).unwrap_or(if frame < 0 { i64::MIN } else { i64::MAX })
    }
}

fn nanos_as_frames(nanos: i128, sample_rate: u32) -> i128 {
    let scaled = nanos * i128::from(sample_rate);
    let half = NANOS_A_SECOND / 2;
    if scaled >= 0 { (scaled + half) / NANOS_A_SECOND } else { (scaled - half) / NANOS_A_SECOND }
}

const NEVER_WRITTEN: u64 = 0;

#[derive(Default)]
pub(crate) struct HeardLatest {
    writes: AtomicU64,
    at: AtomicU64,
    frame: AtomicU64,
    sample_rate: AtomicU32,
}

impl HeardLatest {
    pub(crate) fn write(&self, heard: WhenHeard) {
        let before = self.writes.load(Ordering::Relaxed);
        self.writes.store(before.wrapping_add(1), Ordering::Relaxed);
        fence(Ordering::Release);
        self.at.store(heard.at.nanos(), Ordering::Relaxed);
        self.frame.store(heard.frame, Ordering::Relaxed);
        self.sample_rate.store(heard.sample_rate, Ordering::Relaxed);
        self.writes.store(before.wrapping_add(2), Ordering::Release);
    }

    pub(crate) fn read(&self) -> Option<WhenHeard> {
        loop {
            let before = self.writes.load(Ordering::Acquire);
            if before == NEVER_WRITTEN {
                return None;
            }
            let heard = WhenHeard {
                at: Moment::from_nanos(self.at.load(Ordering::Relaxed)),
                frame: self.frame.load(Ordering::Relaxed),
                sample_rate: self.sample_rate.load(Ordering::Relaxed),
            };
            fence(Ordering::Acquire);
            let after = self.writes.load(Ordering::Relaxed);
            if before == after && is_settled(before) {
                return Some(heard);
            }
            std::hint::spin_loop();
        }
    }
}

fn is_settled(writes: u64) -> bool {
    writes.is_multiple_of(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    const A_SECOND: u64 = 1_000_000_000;
    const A_MILLISECOND: u64 = 1_000_000;

    fn heard(at_nanos: u64, frame: u64, sample_rate: u32) -> WhenHeard {
        WhenHeard { at: Moment::from_nanos(at_nanos), frame, sample_rate }
    }

    #[test]
    fn the_moment_a_block_is_heard_is_its_frame() {
        let anchor = heard(5 * A_SECOND, 12_000, 48_000);

        assert_eq!(anchor.frame_at(Moment::from_nanos(5 * A_SECOND)), 12_000);
    }

    #[test]
    fn a_moment_later_or_earlier_is_that_many_output_frames_on_or_back() {
        let anchor = heard(5 * A_SECOND, 12_000, 48_000);

        assert_eq!(anchor.frame_at(Moment::from_nanos(5 * A_SECOND + 10 * A_MILLISECOND)), 12_480);
        assert_eq!(anchor.frame_at(Moment::from_nanos(5 * A_SECOND - 10 * A_MILLISECOND)), 11_520);
        assert_eq!(anchor.frame_at(Moment::from_nanos(4 * A_SECOND)), -36_000);
    }

    #[test]
    fn a_moment_between_two_frames_is_heard_at_the_nearer() {
        let anchor = heard(0, 0, 48_000);
        let a_frame = A_SECOND / 48_000;

        assert_eq!(anchor.frame_at(Moment::from_nanos(a_frame * 2 / 5)), 0);
        assert_eq!(anchor.frame_at(Moment::from_nanos(a_frame * 3 / 5 + 1)), 1);
    }

    #[test]
    fn a_sample_of_a_16_khz_mic_block_is_heard_at_the_48_khz_frame_of_its_own_moment() {
        let block_captured_at = Moment::from_nanos(2 * A_SECOND);
        let anchor = heard(2 * A_SECOND + 30 * A_MILLISECOND, 96_000, 48_000);

        let first = block_captured_at.after_samples(0, 16_000);
        let tenth_of_a_second_in = block_captured_at.after_samples(1_600, 16_000);
        let one_sample_in = block_captured_at.after_samples(1, 16_000);

        assert_eq!(anchor.frame_at(first), 96_000 - 1_440);
        assert_eq!(anchor.frame_at(tenth_of_a_second_in), 96_000 - 1_440 + 4_800);
        assert_eq!(anchor.frame_at(one_sample_in), 96_000 - 1_440 + 3);
    }

    #[test]
    fn a_44_1_khz_mic_sample_lands_on_the_48_khz_frame_nearest_its_moment() {
        let anchor = heard(A_SECOND, 0, 48_000);

        assert_eq!(anchor.frame_at(Moment::from_nanos(A_SECOND).after_samples(44_100, 44_100)), 48_000);
        assert_eq!(anchor.frame_at(Moment::from_nanos(A_SECOND).after_samples(441, 44_100)), 480);
        assert_eq!(anchor.frame_at(Moment::from_nanos(A_SECOND).after_samples(1, 44_100)), 1);
    }

    fn timestamp(callback_nanos: u64, playback_nanos: u64) -> OutputTimestamp {
        OutputTimestamp { callback: Moment::from_nanos(callback_nanos), playback: Moment::from_nanos(playback_nanos) }
    }

    #[test]
    fn the_latency_is_how_long_after_the_callback_its_block_is_heard_in_frames_to_the_nearest() {
        assert_eq!(timestamp(A_SECOND, A_SECOND + 10 * A_MILLISECOND).latency_frames(48_000), 480);
        assert_eq!(timestamp(A_SECOND, A_SECOND + 10 * A_MILLISECOND).latency_frames(44_100), 441);
        assert_eq!(timestamp(0, 5_208_333).latency_frames(48_000), 250);
        assert_eq!(timestamp(A_SECOND, A_SECOND).latency_frames(48_000), 0);
    }

    #[test]
    fn a_timestamp_heard_later_by_frames_moves_only_its_playback() {
        let heard_later = timestamp(A_SECOND, A_SECOND + 10 * A_MILLISECOND).heard_later_by(480, 48_000);

        assert_eq!(heard_later, timestamp(A_SECOND, A_SECOND + 20 * A_MILLISECOND));
    }

    #[test]
    fn a_block_said_to_be_heard_before_its_callback_has_no_latency() {
        assert_eq!(timestamp(A_SECOND, A_SECOND - A_MILLISECOND).latency_frames(48_000), 0);
    }

    #[test]
    fn nothing_is_heard_before_the_first_block_is_written() {
        assert_eq!(HeardLatest::default().read(), None);
    }

    #[test]
    fn the_latest_block_written_is_the_one_read() {
        let latest = HeardLatest::default();
        latest.write(heard(1, 2, 48_000));
        latest.write(heard(3, 4, 44_100));

        assert_eq!(latest.read(), Some(heard(3, 4, 44_100)));
    }

    #[test]
    fn a_reader_on_another_thread_only_ever_sees_a_whole_block() {
        let latest = std::sync::Arc::new(HeardLatest::default());
        let writer = std::sync::Arc::clone(&latest);
        let writing = std::thread::spawn(move || {
            for n in 1..=20_000u64 {
                writer.write(heard(n, n * 2, 48_000));
            }
        });
        while !writing.is_finished() {
            if let Some(seen) = latest.read() {
                assert_eq!(seen.frame, seen.at.nanos() * 2);
            }
        }
        writing.join().unwrap();
        assert_eq!(latest.read(), Some(heard(20_000, 40_000, 48_000)));
    }
}
