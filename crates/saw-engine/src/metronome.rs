use std::f32::consts::TAU;

use saw_core::{FrameClock, TimeSignature};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metronome {
    On,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
    Accented,
    Plain,
}

pub fn count_on(clock: FrameClock, meter: TimeSignature, frame: u64) -> Option<Count> {
    let ticks_a_count = meter.ticks_per_beat();
    let count = clock.tick_at(frame) / ticks_a_count;
    if clock.frame_at(count * ticks_a_count) != frame {
        return None;
    }
    Some(if count.is_multiple_of(u64::from(meter.beats_per_bar())) { Count::Accented } else { Count::Plain })
}

const CLICK_SECONDS: f32 = 0.03;
const ACCENTED_HZ: f32 = 1_760.0;
const PLAIN_HZ: f32 = 1_320.0;
pub const ACCENTED_LEVEL: f32 = 0.5;
pub const PLAIN_LEVEL: f32 = 0.35;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Click {
    phase: f32,
    step: f32,
    level: f32,
    frames_left: u32,
    length: u32,
}

impl Click {
    pub const SILENT: Click = Click { phase: 0.0, step: 0.0, level: 0.0, frames_left: 0, length: 0 };

    pub fn struck(count: Count, sample_rate: u32) -> Click {
        let (hz, level) = match count {
            Count::Accented => (ACCENTED_HZ, ACCENTED_LEVEL),
            Count::Plain => (PLAIN_HZ, PLAIN_LEVEL),
        };
        let length = ((CLICK_SECONDS * sample_rate as f32).round() as u32).max(1);
        Click { phase: 0.0, step: TAU * hz / sample_rate as f32, level, frames_left: length, length }
    }

    pub fn struck_on(self, count: Option<Count>, sample_rate: u32) -> Click {
        count.map_or(self, |count| Click::struck(count, sample_rate))
    }

    pub fn next(self) -> (Click, f32) {
        if self.frames_left == 0 {
            return (Click::SILENT, 0.0);
        }
        let phase = (self.phase + self.step) % TAU;
        let left = self.frames_left as f32 / self.length as f32;
        let sample = self.level * left * left * phase.sin();
        (Click { phase, frames_left: self.frames_left - 1, ..self }, sample)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RATE: u32 = 48_000;
    const AT_120_BPM: f64 = 120.0;
    const HALF_A_SECOND: u64 = SAMPLE_RATE as u64 / 2;
    const A_QUARTER_SECOND: u64 = SAMPLE_RATE as u64 / 4;
    const CLICK_FRAMES: usize = 1_440;

    fn clock() -> FrameClock {
        FrameClock::new(AT_120_BPM, SAMPLE_RATE)
    }

    fn counts(meter: TimeSignature, frames: u64) -> Vec<(u64, Count)> {
        (0..frames).filter_map(|frame| count_on(clock(), meter, frame).map(|count| (frame, count))).collect()
    }

    #[test]
    fn in_4_4_a_quarter_note_is_a_count_and_the_first_of_each_four_is_accented() {
        let heard = counts(TimeSignature::new(4, 4), 9 * HALF_A_SECOND);
        let expected: Vec<(u64, Count)> =
            (0..9).map(|n| (n * HALF_A_SECOND, if n % 4 == 0 { Count::Accented } else { Count::Plain })).collect();
        assert_eq!(heard, expected);
    }

    #[test]
    fn in_6_8_an_eighth_note_is_a_count_and_the_first_of_each_six_is_accented() {
        let heard = counts(TimeSignature::new(6, 8), 13 * A_QUARTER_SECOND);
        let expected: Vec<(u64, Count)> =
            (0..13).map(|n| (n * A_QUARTER_SECOND, if n % 6 == 0 { Count::Accented } else { Count::Plain })).collect();
        assert_eq!(heard, expected);
    }

    #[test]
    fn a_count_whose_tick_falls_between_frames_is_on_the_frame_its_tick_rounds_to() {
        let clock = FrameClock::new(97.0, 44_100);
        let meter = TimeSignature::new(3, 4);
        for count in 0..20 {
            let frame = clock.frame_at(count * meter.ticks_per_beat());
            assert!(count_on(clock, meter, frame).is_some(), "count {count} at {frame}");
            assert_eq!(count_on(clock, meter, frame + 1), None);
            assert_eq!(count_on(clock, meter, frame.saturating_sub(1)).filter(|_| frame > 0), None);
        }
    }

    fn rung(mut click: Click, frames: usize) -> Vec<f32> {
        (0..frames)
            .map(|_| {
                let (next, sample) = click.next();
                click = next;
                sample
            })
            .collect()
    }

    fn crossings(samples: &[f32]) -> usize {
        samples.windows(2).filter(|pair| (pair[0] < 0.0) != (pair[1] < 0.0)).count()
    }

    fn peak(samples: &[f32]) -> f32 {
        samples.iter().fold(0.0, |peak, s| peak.max(s.abs()))
    }

    #[test]
    fn a_click_sounds_from_its_first_frame_for_30_ms_and_is_then_silent() {
        let samples = rung(Click::struck(Count::Plain, SAMPLE_RATE), 2 * CLICK_FRAMES);
        assert_ne!(samples[0], 0.0);
        assert!(samples[..CLICK_FRAMES].iter().all(|s| *s != 0.0));
        assert!(samples[CLICK_FRAMES..].iter().all(|s| *s == 0.0));
        assert_eq!(rung(Click::SILENT, 10), vec![0.0; 10]);
    }

    #[test]
    fn a_click_falls_away_to_nothing_with_no_step_at_its_end() {
        let samples = rung(Click::struck(Count::Accented, SAMPLE_RATE), CLICK_FRAMES);
        assert!(samples[CLICK_FRAMES - 1].abs() < 1e-6);
        assert!(peak(&samples) <= ACCENTED_LEVEL);
    }

    #[test]
    fn an_accented_click_is_louder_and_higher_than_a_plain_one() {
        let accented = rung(Click::struck(Count::Accented, SAMPLE_RATE), CLICK_FRAMES);
        let plain = rung(Click::struck(Count::Plain, SAMPLE_RATE), CLICK_FRAMES);
        assert!(peak(&accented) > peak(&plain));
        assert!(crossings(&accented) > crossings(&plain));
    }

    #[test]
    fn a_click_is_struck_afresh_on_a_count_and_rings_on_where_there_is_none() {
        let ringing = Click::struck(Count::Plain, SAMPLE_RATE).next().0;
        assert_eq!(ringing.struck_on(None, SAMPLE_RATE), ringing);
        assert_eq!(ringing.struck_on(Some(Count::Accented), SAMPLE_RATE), Click::struck(Count::Accented, SAMPLE_RATE));
    }
}
