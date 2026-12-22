use std::f32::consts::FRAC_PI_2;
use std::ops::Range;

use saw_core::Fades;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegionFades {
    pub clip_start_tick: u64,
    pub clip_end_tick: u64,
    pub in_frames: usize,
    pub out_frames: usize,
}

impl RegionFades {
    pub const NONE: RegionFades = RegionFades { clip_start_tick: 0, clip_end_tick: 0, in_frames: 0, out_frames: 0 };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Ramp {
    start: u64,
    end: u64,
}

impl Ramp {
    fn through(&self, frame: u64) -> Option<f32> {
        (self.start..self.end).contains(&frame).then(|| (frame - self.start) as f32 / (self.end - self.start) as f32)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FadeWindow {
    rising: Ramp,
    falling: Ramp,
}

impl FadeWindow {
    pub fn over(clip: Range<u64>, in_frames: usize, out_frames: usize) -> FadeWindow {
        let length = clip.end.saturating_sub(clip.start);
        let fitted = Fades { in_frames: in_frames as u64, out_frames: out_frames as u64 }.fitted_to(length);
        FadeWindow {
            rising: Ramp { start: clip.start, end: clip.start + fitted.in_frames },
            falling: Ramp { start: clip.end - fitted.out_frames, end: clip.end },
        }
    }

    pub fn heard_until(fades: RegionFades, frame_at: impl Fn(u64) -> u64, sound_end: u64) -> FadeWindow {
        let start = frame_at(fades.clip_start_tick);
        FadeWindow::over(start..frame_at(fades.clip_end_tick).min(sound_end).max(start), fades.in_frames, fades.out_frames)
    }

    pub fn gain_at(&self, frame: u64) -> f32 {
        if let Some(risen) = self.rising.through(frame) {
            return equal_power(risen);
        }
        if let Some(fallen) = self.falling.through(frame) {
            return equal_power(1.0 - fallen);
        }
        1.0
    }
}

pub fn equal_power(risen: f32) -> f32 {
    (risen.clamp(0.0, 1.0) * FRAC_PI_2).sin()
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: u64 = 1_000;
    const END: u64 = 5_000;

    fn window(in_frames: usize, out_frames: usize) -> FadeWindow {
        FadeWindow::over(START..END, in_frames, out_frames)
    }

    #[test]
    fn with_no_fades_every_frame_is_heard_in_full() {
        let none = window(0, 0);

        assert!([0, START, START + 1, END - 1, END, END + 10].iter().all(|frame| none.gain_at(*frame) == 1.0));
    }

    #[test]
    fn a_fade_in_rises_from_nothing_along_a_quarter_sine_and_is_full_once_it_ends() {
        let faded = window(1_000, 0);

        assert_eq!(faded.gain_at(START), 0.0);
        assert!((faded.gain_at(START + 500) - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-6, "half way through is -3 dB, so it sounds even");
        assert_eq!(faded.gain_at(START + 1_000), 1.0);
        assert_eq!(faded.gain_at(START - 1), 1.0);
    }

    #[test]
    fn a_fade_out_falls_along_the_same_curve_to_nearly_nothing_on_the_clips_last_frame() {
        let faded = window(0, 1_000);

        assert_eq!(faded.gain_at(END - 1_001), 1.0);
        assert_eq!(faded.gain_at(END - 1_000), 1.0);
        assert!((faded.gain_at(END - 500) - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-6);
        assert!(faded.gain_at(END - 1) < 0.002);
        assert_eq!(faded.gain_at(END), 1.0);
    }

    #[test]
    fn the_gain_only_rises_through_a_fade_in_and_only_falls_through_a_fade_out() {
        let faded = window(1_000, 1_000);
        let gains: Vec<f32> = (START..END).map(|frame| faded.gain_at(frame)).collect();

        assert!(gains[..1_000].windows(2).all(|pair| pair[0] < pair[1]));
        assert!(gains[3_000..].windows(2).all(|pair| pair[0] > pair[1]));
        assert!(gains[1_000..3_000].iter().all(|gain| *gain == 1.0));
    }

    #[test]
    fn fades_longer_than_the_clip_are_fitted_the_fade_in_first() {
        assert_eq!(window(10_000, 10_000), FadeWindow { rising: Ramp { start: START, end: END }, falling: Ramp { start: END, end: END } });
        assert_eq!(window(3_000, 3_000), FadeWindow { rising: Ramp { start: START, end: 4_000 }, falling: Ramp { start: 4_000, end: END } });
    }

    #[test]
    fn a_window_is_placed_from_the_clips_ticks_in_frames() {
        let fades = RegionFades { clip_start_tick: 10, clip_end_tick: 50, in_frames: 20, out_frames: 30 };

        assert_eq!(FadeWindow::heard_until(fades, |tick| tick * 100, u64::MAX), FadeWindow { rising: Ramp { start: 1_000, end: 1_020 }, falling: Ramp { start: 4_970, end: 5_000 } });
    }
}
