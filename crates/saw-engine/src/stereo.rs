use std::ops::{Add, Mul};

const LEFT: usize = 0;
const RIGHT: usize = 1;
const ONE_CHANNEL: usize = 1;
const HALF: f32 = 0.5;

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

    pub fn on_channel(self, index: usize, channels: usize) -> f32 {
        if channels == ONE_CHANNEL {
            return self.mixed_down();
        }
        match index {
            LEFT => self.left,
            RIGHT => self.right,
            _ => 0.0,
        }
    }

    fn mixed_down(self) -> f32 {
        (self.left + self.right) * HALF
    }

    pub fn write_to(self, frame: &mut [f32]) {
        let channels = frame.len();
        for (index, sample) in frame.iter_mut().enumerate() {
            *sample = self.on_channel(index, channels);
        }
    }
}

impl Add for Stereo {
    type Output = Stereo;

    fn add(self, other: Stereo) -> Stereo {
        Stereo { left: self.left + other.left, right: self.right + other.right }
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

    const APART: Stereo = Stereo { left: 0.25, right: -0.75 };

    #[test]
    fn one_channel_carries_the_two_sides_mixed_down() {
        assert_eq!(APART.on_channel(0, 1), -0.25);
    }

    #[test]
    fn a_centred_sample_mixed_down_is_the_sample_itself() {
        for sample in [0.3, -1.0, f32::MIN_POSITIVE, 1.0e-30] {
            assert_eq!(Stereo::centred(sample).on_channel(0, 1), sample);
        }
    }

    #[test]
    fn the_first_channel_carries_the_left_and_the_second_the_right() {
        assert_eq!((APART.on_channel(0, 2), APART.on_channel(1, 2)), (0.25, -0.75));
    }

    #[test]
    fn every_channel_past_the_second_is_silent() {
        let mut frame = [f32::NAN; 6];
        APART.write_to(&mut frame);
        assert_eq!(frame, [0.25, -0.75, 0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn sides_add_and_take_a_gain_each_on_its_own() {
        let other = Stereo { left: 0.5, right: 0.25 };
        assert_eq!(APART + other, Stereo { left: 0.75, right: -0.5 });
        assert_eq!(APART * 2.0, Stereo { left: 0.5, right: -1.5 });
        assert_eq!(Stereo::SILENCE + APART, APART);
    }
}
