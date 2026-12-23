use std::ops::Mul;

use crate::stereo::Stereo;

const ARRIVED: f32 = 1e-5;
const LEVEL_GLIDE_SECONDS: f32 = 0.01;
const FLUSHED_BELOW: f32 = 1e-20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gains {
    pub left: f32,
    pub right: f32,
}

impl Gains {
    pub const SILENT: Gains = Gains::both(0.0);
    pub const UNITY: Gains = Gains::both(1.0);

    pub const fn both(gain: f32) -> Gains {
        Gains { left: gain, right: gain }
    }

    pub fn glided_to(self, target: Gains, glide: f32) -> Gains {
        Gains { left: glided(self.left, target.left, glide), right: glided(self.right, target.right, glide) }
    }

    pub fn each_side(self, side: impl Fn(f32) -> f32) -> Gains {
        Gains { left: side(self.left), right: side(self.right) }
    }
}

impl Mul<f32> for Gains {
    type Output = Gains;

    fn mul(self, level: f32) -> Gains {
        self.each_side(|side| side * level)
    }
}

impl Mul<Gains> for Stereo {
    type Output = Stereo;

    fn mul(self, gains: Gains) -> Stereo {
        Stereo { left: self.left * gains.left, right: self.right * gains.right }
    }
}

pub(crate) fn kept_each_frame(seconds: f32, sample_rate: f32) -> f32 {
    (-1.0 / (seconds * sample_rate)).exp()
}

pub(crate) fn level_glide(sample_rate: u32) -> f32 {
    1.0 - kept_each_frame(LEVEL_GLIDE_SECONDS, sample_rate as f32)
}

pub(crate) fn glided(gain: f32, target: f32, glide: f32) -> f32 {
    let next = a_share_of_the_way(gain, target, glide);
    if arrived(gain, target) || stalled(gain, next) { target } else { next }
}

fn stalled(gain: f32, next: f32) -> bool {
    next == gain
}

fn a_share_of_the_way(gain: f32, target: f32, glide: f32) -> f32 {
    gain + (target - gain) * glide
}

pub(crate) fn flushed(value: f32) -> f32 {
    if value.abs() < FLUSHED_BELOW { 0.0 } else { value }
}

pub(crate) fn arrived(gain: f32, target: f32) -> bool {
    (target - gain).abs() < ARRIVED
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDES_APART: Stereo = Stereo { left: 0.5, right: -0.25 };

    #[test]
    fn a_gain_glides_by_its_share_of_the_way_and_arrives_once_nearer_than_the_threshold() {
        assert_eq!(glided(1.0, 0.0, 0.25), 0.75);
        assert_eq!(glided(ARRIVED, 0.0, 0.25), ARRIVED * 0.75);
        assert_eq!(glided(ARRIVED / 2.0, 0.0, 0.25), 0.0);
    }

    fn glided_for_fifteen_glide_times(from: Gains, to: Gains) -> Gains {
        let sample_rate = 48_000;
        let fifteen_glide_times = (15.0 * LEVEL_GLIDE_SECONDS * sample_rate as f32).round() as usize;
        (0..fifteen_glide_times).fold(from, |gains, _| gains.glided_to(to, level_glide(sample_rate)))
    }

    #[test]
    fn a_level_glides_down_to_a_half_and_back_up_to_unity_exactly() {
        let halved = glided_for_fifteen_glide_times(Gains::UNITY, Gains::both(0.5));
        assert_eq!(halved, Gains::both(0.5));
        assert_eq!(glided_for_fifteen_glide_times(halved, Gains::UNITY), Gains::UNITY);
    }

    #[test]
    fn a_gain_arrives_once_its_step_no_longer_moves_it() {
        let farther_than_the_threshold = 0.5 + 2.0 * ARRIVED;
        assert_eq!(glided(farther_than_the_threshold, 0.5, 0.001), 0.5);
        let moved = glided(farther_than_the_threshold, 0.5, 0.5);
        assert!(moved < farther_than_the_threshold && moved > 0.5);
    }

    #[test]
    fn each_side_glides_on_its_own() {
        let gliding = Gains { left: 1.0, right: 0.0 }.glided_to(Gains { left: 0.0, right: 1.0 }, 0.25);
        assert_eq!(gliding, Gains { left: 0.75, right: 0.25 });
        assert_eq!(Gains::UNITY.glided_to(Gains::UNITY, 0.25), Gains::UNITY);
    }

    #[test]
    fn a_sample_is_scaled_side_by_side_and_unity_leaves_it_exactly_as_it_was() {
        assert_eq!(SIDES_APART * Gains { left: 2.0, right: 0.0 }, Stereo { left: 1.0, right: 0.0 });
        assert_eq!(SIDES_APART * Gains::UNITY, SIDES_APART);
        assert_eq!(SIDES_APART * Gains::both(0.5), SIDES_APART * 0.5);
    }

    #[test]
    fn a_level_scales_both_sides() {
        assert_eq!(Gains { left: 1.0, right: 0.5 } * 0.5, Gains { left: 0.5, right: 0.25 });
        assert_eq!(Gains::UNITY * 0.3, Gains::both(0.3));
    }
}
