use std::f32::consts::FRAC_PI_2;
use std::ops::Range;

use saw_core::Fades;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegionFades {
    pub clip_start_tick: u64,
    pub clip_end_tick: u64,
    pub in_frames: usize,
    pub out_frames: usize,
    pub crossing_in: Crossing,
    pub crossing_out: Crossing,
    pub is_a_render: bool,
    pub song_cuts_at_tick: Option<u64>,
}

impl RegionFades {
    pub const NONE: RegionFades =
        RegionFades { clip_start_tick: 0, clip_end_tick: 0, in_frames: 0, out_frames: 0, crossing_in: Crossing::NONE, crossing_out: Crossing::NONE, is_a_render: false, song_cuts_at_tick: None };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    EqualPower,
    EqualGain,
}

impl Shape {
    pub fn risen(self, through: f32) -> f32 {
        match self {
            Shape::EqualPower => equal_power(through),
            Shape::EqualGain => equal_power(through).powi(2),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Crossing {
    pub half_frames: usize,
    pub shape: Shape,
}

impl Crossing {
    pub const NONE: Crossing = Crossing { half_frames: 0, shape: Shape::EqualPower };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Ramp {
    start: u64,
    end: u64,
    shape: Shape,
}

impl Ramp {
    const fn of(start: u64, end: u64) -> Ramp {
        Ramp { start, end, shape: Shape::EqualPower }
    }

    fn around(frame: u64, crossing: Crossing) -> Ramp {
        let half = crossing.half_frames as u64;
        Ramp { start: frame.saturating_sub(half), end: frame.saturating_add(half), shape: crossing.shape }
    }

    fn has_fallen_by(&self, frame: u64) -> bool {
        self.start < self.end && frame >= self.end
    }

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
            rising: Ramp::of(clip.start, clip.start + fitted.in_frames),
            falling: Ramp::of(clip.end - fitted.out_frames, clip.end),
        }
    }

    pub fn heard_until(fades: RegionFades, frame_at: impl Fn(u64) -> u64, sound_end: u64) -> FadeWindow {
        let start = frame_at(fades.clip_start_tick);
        let cut = fades.song_cuts_at_tick.map_or(u64::MAX, &frame_at);
        let end = frame_at(fades.clip_end_tick).min(cut).min(sound_end).max(start);
        let unless_crossed = |crossing: Crossing, frames: usize| if crossing.half_frames > 0 { 0 } else { frames };
        let mut window = FadeWindow::over(start..end, unless_crossed(fades.crossing_in, fades.in_frames), unless_crossed(fades.crossing_out, fades.out_frames));
        if fades.crossing_in.half_frames > 0 {
            window.rising = Ramp::around(start, fades.crossing_in);
        }
        if fades.crossing_out.half_frames > 0 {
            window.falling = Ramp::around(end, fades.crossing_out);
        }
        window
    }

    pub fn gain_at(&self, frame: u64) -> f32 {
        if let Some(risen) = self.rising.through(frame) {
            return self.rising.shape.risen(risen);
        }
        if let Some(fallen) = self.falling.through(frame) {
            return self.falling.shape.risen(1.0 - fallen);
        }
        if self.falling.has_fallen_by(frame) {
            return 0.0;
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
    fn a_fade_out_falls_along_the_same_curve_to_nearly_nothing_on_the_clips_last_frame_and_stays_at_nothing_past_it() {
        let faded = window(0, 1_000);

        assert_eq!(faded.gain_at(END - 1_001), 1.0);
        assert_eq!(faded.gain_at(END - 1_000), 1.0);
        assert!((faded.gain_at(END - 500) - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-6);
        assert!(faded.gain_at(END - 1) < 0.002);
        assert_eq!(faded.gain_at(END), 0.0);
        assert_eq!(window(0, 0).gain_at(END), 1.0, "with no fade out nothing falls");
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
        assert_eq!(window(10_000, 10_000), FadeWindow { rising: Ramp::of(START, END), falling: Ramp::of(END, END) });
        assert_eq!(window(3_000, 3_000), FadeWindow { rising: Ramp::of(START, 4_000), falling: Ramp::of(4_000, END) });
    }

    fn crossed(shape: Shape) -> (FadeWindow, FadeWindow) {
        let crossing = Crossing { half_frames: 500, shape };
        let first = RegionFades { clip_start_tick: 0, clip_end_tick: 40, out_frames: 300, crossing_out: crossing, ..RegionFades::NONE };
        let second = RegionFades { clip_start_tick: 40, clip_end_tick: 90, in_frames: 300, crossing_in: crossing, ..RegionFades::NONE };
        let window = |fades| FadeWindow::heard_until(fades, |tick| tick * 100, u64::MAX);
        (window(first), window(second))
    }

    #[test]
    fn a_crossfade_falls_and_rises_across_the_join_in_place_of_the_fades_there() {
        let (first, second) = crossed(Shape::EqualPower);
        let join = 4_000;

        assert_eq!((first.gain_at(join - 501), second.gain_at(join + 500)), (1.0, 1.0));
        assert_eq!(second.gain_at(join - 500), 0.0);
        assert!((first.gain_at(join) - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-6);
        assert!((second.gain_at(join) - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-6);
        assert!(first.gain_at(join + 499) < 0.01);
    }

    #[test]
    fn across_an_equal_power_crossfade_the_two_gains_squared_come_to_one() {
        let (first, second) = crossed(Shape::EqualPower);

        assert!((3_500..4_500).all(|frame| (first.gain_at(frame).powi(2) + second.gain_at(frame).powi(2) - 1.0).abs() < 1e-5));
    }

    #[test]
    fn across_an_equal_gain_crossfade_the_two_gains_come_to_one() {
        let (first, second) = crossed(Shape::EqualGain);

        assert!((3_500..4_500).all(|frame| (first.gain_at(frame) + second.gain_at(frame) - 1.0).abs() < 1e-5));
    }

    #[test]
    fn a_window_is_placed_from_the_clips_ticks_in_frames() {
        let fades = RegionFades { clip_start_tick: 10, clip_end_tick: 50, in_frames: 20, out_frames: 30, ..RegionFades::NONE };

        assert_eq!(FadeWindow::heard_until(fades, |tick| tick * 100, u64::MAX), FadeWindow { rising: Ramp::of(1_000, 1_020), falling: Ramp::of(4_970, 5_000) });
    }
}
