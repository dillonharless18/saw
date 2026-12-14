use std::f32::consts::TAU;

use saw_core::{ClickSound, FrameClock, TimeSignature};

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

const ACCENTED_HZ: f32 = 1_760.0;
const PLAIN_HZ: f32 = 1_320.0;
pub const ACCENTED_LEVEL: f32 = 0.5;
pub const PLAIN_LEVEL: f32 = 0.35;

pub fn frames_of_a_click(sound: ClickSound, sample_rate: u32) -> u32 {
    ((sound.seconds() * sample_rate as f32).round() as u32).max(1)
}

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

    pub fn struck(count: Count, sound: ClickSound, sample_rate: u32) -> Click {
        let (hz, level) = match count {
            Count::Accented => (ACCENTED_HZ, ACCENTED_LEVEL),
            Count::Plain => (PLAIN_HZ, PLAIN_LEVEL),
        };
        let length = frames_of_a_click(sound, sample_rate);
        Click { phase: 0.0, step: TAU * hz * sound.pitch_ratio() / sample_rate as f32, level: level * sound.level(), frames_left: length, length }
    }

    pub fn struck_on(self, count: Option<Count>, sound: ClickSound, sample_rate: u32) -> Click {
        count.map_or(self, |count| Click::struck(count, sound, sample_rate))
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

    #[cfg(test)]
    pub fn rung_for(mut self, frames: usize) -> Vec<f32> {
        (0..frames)
            .map(|_| {
                let (next, sample) = self.next();
                self = next;
                sample
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AS_BUILT: ClickSound = ClickSound::AS_BUILT;
    const SAMPLE_RATE: u32 = 48_000;
    const AT_120_BPM: f64 = 120.0;
    const HALF_A_SECOND: u64 = SAMPLE_RATE as u64 / 2;
    const A_QUARTER_SECOND: u64 = SAMPLE_RATE as u64 / 4;
    const CLICK_FRAMES: usize = 1_440;
    const COUNTS_CHECKED: u64 = 9;
    const AN_UNEVEN_TEMPO: f64 = 97.0;
    const CD_RATE: u32 = 44_100;
    const BELOW_HEARING: f32 = 1e-6;

    fn clock() -> FrameClock {
        FrameClock::new(AT_120_BPM, SAMPLE_RATE)
    }

    fn counts(meter: TimeSignature, frames: u64) -> Vec<(u64, Count)> {
        (0..frames).filter_map(|frame| count_on(clock(), meter, frame).map(|count| (frame, count))).collect()
    }

    #[test]
    fn a_click_lasts_30_ms_at_any_rate_and_never_less_than_a_frame() {
        assert_eq!(frames_of_a_click(AS_BUILT, SAMPLE_RATE) as usize, CLICK_FRAMES);
        assert_eq!(frames_of_a_click(AS_BUILT, CD_RATE), 1_323);
        assert_eq!(frames_of_a_click(AS_BUILT, 1), 1);
    }

    #[test]
    fn in_4_4_a_quarter_note_is_a_count_and_the_first_of_each_four_is_accented() {
        let heard = counts(TimeSignature::new(4, 4), COUNTS_CHECKED * HALF_A_SECOND);
        let expected: Vec<(u64, Count)> =
            (0..COUNTS_CHECKED).map(|n| (n * HALF_A_SECOND, if n % 4 == 0 { Count::Accented } else { Count::Plain })).collect();
        assert_eq!(heard, expected);
    }

    #[test]
    fn in_6_8_an_eighth_note_is_a_count_and_the_first_of_each_six_is_accented() {
        let heard = counts(TimeSignature::new(6, 8), COUNTS_CHECKED * A_QUARTER_SECOND);
        let expected: Vec<(u64, Count)> =
            (0..COUNTS_CHECKED).map(|n| (n * A_QUARTER_SECOND, if n % 6 == 0 { Count::Accented } else { Count::Plain })).collect();
        assert_eq!(heard, expected);
    }

    #[test]
    fn a_count_whose_tick_falls_between_frames_is_on_the_frame_its_tick_rounds_to() {
        let clock = FrameClock::new(AN_UNEVEN_TEMPO, CD_RATE);
        let meter = TimeSignature::new(3, 4);
        assert!(count_on(clock, meter, 0).is_some());
        for count in 1..COUNTS_CHECKED {
            let frame = clock.frame_at(count * meter.ticks_per_beat());
            assert!(count_on(clock, meter, frame).is_some(), "count {count} at {frame}");
            assert_eq!(count_on(clock, meter, frame + 1), None);
            assert_eq!(count_on(clock, meter, frame - 1), None);
        }
    }

    fn crossings(samples: &[f32]) -> usize {
        samples.windows(2).filter(|pair| (pair[0] < 0.0) != (pair[1] < 0.0)).count()
    }

    fn peak(samples: &[f32]) -> f32 {
        samples.iter().fold(0.0, |peak, s| peak.max(s.abs()))
    }

    #[test]
    fn a_click_sounds_from_its_first_frame_for_30_ms_and_is_then_silent() {
        let samples = Click::struck(Count::Plain, AS_BUILT, SAMPLE_RATE).rung_for(2 * CLICK_FRAMES);
        assert_ne!(samples[0], 0.0);
        assert!(samples[..CLICK_FRAMES].iter().all(|s| *s != 0.0));
        assert!(samples[CLICK_FRAMES..].iter().all(|s| *s == 0.0));
        assert_eq!(Click::SILENT.rung_for(CLICK_FRAMES), vec![0.0; CLICK_FRAMES]);
    }

    #[test]
    fn a_click_falls_away_to_nothing_with_no_step_at_its_end() {
        let samples = Click::struck(Count::Accented, AS_BUILT, SAMPLE_RATE).rung_for(CLICK_FRAMES);
        assert!(samples[CLICK_FRAMES - 1].abs() < BELOW_HEARING);
        assert!(peak(&samples) <= ACCENTED_LEVEL);
    }

    #[test]
    fn an_accented_click_is_louder_and_higher_than_a_plain_one() {
        let accented = Click::struck(Count::Accented, AS_BUILT, SAMPLE_RATE).rung_for(CLICK_FRAMES);
        let plain = Click::struck(Count::Plain, AS_BUILT, SAMPLE_RATE).rung_for(CLICK_FRAMES);
        assert!(peak(&accented) > peak(&plain));
        assert!(crossings(&accented) > crossings(&plain));
    }

    #[test]
    fn a_click_is_struck_afresh_on_a_count_and_rings_on_where_there_is_none() {
        let ringing = Click::struck(Count::Plain, AS_BUILT, SAMPLE_RATE).next().0;
        assert_eq!(ringing.struck_on(None, AS_BUILT, SAMPLE_RATE), ringing);
        assert_eq!(ringing.struck_on(Some(Count::Accented), AS_BUILT, SAMPLE_RATE), Click::struck(Count::Accented, AS_BUILT, SAMPLE_RATE));
    }
}
