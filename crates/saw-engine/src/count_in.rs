use saw_core::{FrameClock, TimeSignature, TrackId};

use crate::metronome::{Count, count_on};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BarOfClicks {
    clock: FrameClock,
    meter: TimeSignature,
    frame: u64,
}

impl BarOfClicks {
    pub fn new(clock: FrameClock, meter: TimeSignature) -> BarOfClicks {
        BarOfClicks { clock, meter, frame: 0 }
    }

    fn length(self) -> u64 {
        self.clock.frame_at(self.meter.ticks_per_bar())
    }

    pub fn is_over(self) -> bool {
        self.frame >= self.length()
    }

    pub fn step(self) -> (BarOfClicks, Option<Count>) {
        if self.is_over() {
            return (self, None);
        }
        (BarOfClicks { frame: self.frame + 1, ..self }, count_on(self.clock, self.meter, self.frame))
    }

    pub fn beat(self) -> u32 {
        let last_frame = self.length().saturating_sub(1);
        let counted = self.clock.tick_at(self.frame.min(last_frame)) / self.meter.ticks_per_beat();
        counted as u32 + 1
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CountIn {
    track: TrackId,
    bar: BarOfClicks,
}

impl CountIn {
    pub fn a_bar(track: TrackId, clock: FrameClock, meter: TimeSignature) -> CountIn {
        CountIn { track, bar: BarOfClicks::new(clock, meter) }
    }

    pub fn track(self) -> TrackId {
        self.track
    }

    pub fn is_over(self) -> bool {
        self.bar.is_over()
    }

    pub fn step(self) -> (CountIn, Option<Count>) {
        let (bar, count) = self.bar.step();
        (CountIn { bar, ..self }, count)
    }

    pub fn beat(self) -> u32 {
        self.bar.beat()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRACK: TrackId = TrackId(3);
    const SAMPLE_RATE: u32 = 48_000;
    const AT_120_BPM: f64 = 120.0;
    const A_BEAT_AT_120: u64 = SAMPLE_RATE as u64 / 2;
    const AN_EIGHTH_AT_120: u64 = A_BEAT_AT_120 / 2;

    fn counted_through(mut count_in: CountIn) -> (Vec<(u64, Count)>, Vec<u32>, u64) {
        let (mut counts, mut beats, mut frames) = (Vec::new(), Vec::new(), 0);
        while !count_in.is_over() {
            beats.push(count_in.beat());
            let (next, count) = count_in.step();
            counts.extend(count.map(|count| (frames, count)));
            count_in = next;
            frames += 1;
        }
        beats.dedup();
        (counts, beats, frames)
    }

    fn accented_then_plain(counts: u64, apart: u64) -> Vec<(u64, Count)> {
        (0..counts).map(|n| (n * apart, if n == 0 { Count::Accented } else { Count::Plain })).collect()
    }

    #[test]
    fn a_bar_of_4_4_counts_four_quarters_with_the_first_accented_and_lasts_the_bar() {
        let count_in = CountIn::a_bar(TRACK, FrameClock::new(AT_120_BPM, SAMPLE_RATE), TimeSignature::new(4, 4));
        let (counts, beats, frames) = counted_through(count_in);
        assert_eq!(counts, accented_then_plain(4, A_BEAT_AT_120));
        assert_eq!(beats, vec![1, 2, 3, 4]);
        assert_eq!(frames, 4 * A_BEAT_AT_120);
    }

    #[test]
    fn a_bar_of_6_8_counts_six_eighths_with_the_first_accented_and_lasts_the_bar() {
        let count_in = CountIn::a_bar(TRACK, FrameClock::new(AT_120_BPM, SAMPLE_RATE), TimeSignature::new(6, 8));
        let (counts, beats, frames) = counted_through(count_in);
        assert_eq!(counts, accented_then_plain(6, AN_EIGHTH_AT_120));
        assert_eq!(beats, vec![1, 2, 3, 4, 5, 6]);
        assert_eq!(frames, 6 * AN_EIGHTH_AT_120);
    }

    #[test]
    fn once_over_a_count_in_stays_over_strikes_nothing_and_shows_its_last_beat() {
        let mut count_in = CountIn::a_bar(TRACK, FrameClock::new(AT_120_BPM, SAMPLE_RATE), TimeSignature::new(3, 4));
        while !count_in.is_over() {
            count_in = count_in.step().0;
        }
        assert_eq!(count_in.step(), (count_in, None));
        assert_eq!(count_in.beat(), 3);
    }
}
