use std::iter::Sum;
use std::ops::{Add, Mul};

const LEFT: usize = 0;
const RIGHT: usize = 1;
const ONE_CHANNEL: usize = 1;
const HALF: f32 = 0.5;
pub(crate) const FULL_SCALE: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stereo {
    pub left: f32,
    pub right: f32,
}

impl Stereo {
    pub const SILENCE: Stereo = Stereo { left: 0.0, right: 0.0 };

    pub fn centred(sample: f32) -> Stereo {
        Stereo { left: sample, right: sample }
    }

    pub fn within_full_scale(self) -> Stereo {
        Stereo { left: within_full_scale(self.left), right: within_full_scale(self.right) }
    }

    pub fn silent_unless_a_number(self) -> Stereo {
        Stereo { left: silent_unless_a_number(self.left), right: silent_unless_a_number(self.right) }
    }

    pub fn write_to(self, frame: &mut [f32], channels: usize) {
        for (index, sample) in frame.iter_mut().enumerate() {
            *sample = self.on_channel(index, channels);
        }
    }

    fn on_channel(self, index: usize, channels: usize) -> f32 {
        if channels == ONE_CHANNEL {
            return self.mixed_down();
        }
        match index {
            LEFT => self.left,
            RIGHT => self.right,
            _ => 0.0,
        }
    }

    pub(crate) fn mixed_down(self) -> f32 {
        (self.left + self.right) * HALF
    }
}

#[cfg(test)]
pub(crate) fn bits_of(audio: &[Stereo]) -> Vec<(u32, u32)> {
    audio.iter().map(|frame| (frame.left.to_bits(), frame.right.to_bits())).collect()
}

fn within_full_scale(sample: f32) -> f32 {
    silent_unless_a_number(sample).clamp(-FULL_SCALE, FULL_SCALE)
}

fn silent_unless_a_number(sample: f32) -> f32 {
    if sample.is_finite() { sample } else { 0.0 }
}

impl Add for Stereo {
    type Output = Stereo;

    fn add(self, other: Stereo) -> Stereo {
        Stereo { left: self.left + other.left, right: self.right + other.right }
    }
}

impl Sum for Stereo {
    fn sum<I: Iterator<Item = Stereo>>(sides: I) -> Stereo {
        sides.fold(Stereo::SILENCE, Add::add)
    }
}

impl Mul<f32> for Stereo {
    type Output = Stereo;

    fn mul(self, gain: f32) -> Stereo {
        Stereo { left: self.left * gain, right: self.right * gain }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDES_APART: Stereo = Stereo { left: 0.25, right: -0.75 };

    #[test]
    fn one_channel_carries_the_two_sides_mixed_down() {
        assert_eq!(SIDES_APART.on_channel(0, 1), -0.25);
    }

    #[test]
    fn a_centred_sample_mixed_down_is_the_sample_itself() {
        for sample in [0.3, -1.0, f32::MIN_POSITIVE, 1.0e-30] {
            assert_eq!(Stereo::centred(sample).on_channel(0, 1), sample);
        }
    }

    #[test]
    fn the_first_channel_carries_the_left_and_the_second_the_right() {
        assert_eq!((SIDES_APART.on_channel(0, 2), SIDES_APART.on_channel(1, 2)), (0.25, -0.75));
    }

    #[test]
    fn every_channel_past_the_second_is_silent() {
        let mut frame = [f32::NAN; 6];
        SIDES_APART.write_to(&mut frame, 6);
        assert_eq!(frame, [0.25, -0.75, 0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn a_frame_cut_short_at_the_end_of_a_buffer_still_carries_its_own_channels() {
        let mut tail = [f32::NAN; 1];
        SIDES_APART.write_to(&mut tail, 2);
        assert_eq!(tail, [0.25]);
    }

    #[test]
    fn voices_sum_side_by_side_from_silence() {
        let voices = [SIDES_APART, Stereo::centred(0.5), Stereo { left: 0.0, right: 0.25 }];
        assert_eq!(voices.into_iter().sum::<Stereo>(), Stereo { left: 0.75, right: 0.0 });
        assert_eq!(std::iter::empty().sum::<Stereo>(), Stereo::SILENCE);
    }

    #[test]
    fn each_side_is_held_within_full_scale_and_one_that_is_not_a_number_is_silent() {
        let sides = |left, right| Stereo { left, right }.within_full_scale();
        assert_eq!(sides(0.25, -0.75), Stereo { left: 0.25, right: -0.75 });
        assert_eq!(sides(1.0, -1.0), Stereo { left: 1.0, right: -1.0 });
        assert_eq!(sides(40.0, -5310.0), Stereo { left: 1.0, right: -1.0 });
        assert_eq!(sides(f32::INFINITY, f32::NEG_INFINITY), Stereo::SILENCE);
        assert_eq!(sides(f32::NAN, 0.5), Stereo { left: 0.0, right: 0.5 });
    }

    #[test]
    fn sides_add_and_take_a_gain_each_on_its_own() {
        let other = Stereo { left: 0.5, right: 0.25 };
        assert_eq!(SIDES_APART + other, Stereo { left: 0.75, right: -0.5 });
        assert_eq!(SIDES_APART * 2.0, Stereo { left: 0.5, right: -1.5 });
        assert_eq!(Stereo::SILENCE + SIDES_APART, SIDES_APART);
    }
}
