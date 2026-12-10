use std::f64::consts::{FRAC_PI_4, SQRT_2};

use crate::gains::Gains;

const AS_RECORDED: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pan(f32);

impl Pan {
    pub const CENTRE: Pan = Pan(0.0);

    pub fn of_the_project(pan: saw_core::Pan) -> Pan {
        Pan::of_the_value(f32::from(pan.towards_the_right()))
    }

    pub fn of_the_value(towards_the_right: f32) -> Pan {
        Pan(towards_the_right / f32::from(saw_core::HARD_SIDE))
    }
}

#[cfg(test)]
impl Pan {
    pub const HARD_LEFT: Pan = Pan(-1.0);
    pub const HARD_RIGHT: Pan = Pan(1.0);

    pub fn new(towards_the_right: f32) -> Pan {
        Pan(towards_the_right.clamp(Pan::HARD_LEFT.0, Pan::HARD_RIGHT.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PanLaw {
    ConstantPower,
    Balance,
}

impl PanLaw {
    pub fn gains(self, pan: Pan) -> Gains {
        match self {
            PanLaw::ConstantPower => constant_power(pan),
            PanLaw::Balance => constant_power(pan).each_side(|side| side.min(AS_RECORDED)),
        }
    }
}

fn constant_power(Pan(towards_the_right): Pan) -> Gains {
    let side = |away_from_it: f32| (SQRT_2 * ((1.0 + away_from_it as f64) * FRAC_PI_4).sin()) as f32;
    Gains { left: side(-towards_the_right), right: side(towards_the_right) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const POWER_AT_CENTRE: f32 = 2.0;
    const THREE_DB_UP: f32 = std::f32::consts::SQRT_2;
    const ROUNDING: f32 = 1e-6;

    fn across_the_range() -> impl Iterator<Item = Pan> {
        (-100..=100).map(|step| Pan::new(step as f32 / 100.0))
    }

    #[test]
    fn centre_leaves_both_sides_exactly_as_they_are_under_either_law() {
        assert_eq!(PanLaw::ConstantPower.gains(Pan::CENTRE), Gains::UNITY);
        assert_eq!(PanLaw::Balance.gains(Pan::CENTRE), Gains::UNITY);
    }

    #[test]
    fn an_instrument_panned_hard_to_one_side_is_silent_on_the_other_and_three_db_up_on_its_own() {
        assert_eq!(PanLaw::ConstantPower.gains(Pan::HARD_LEFT), Gains { left: THREE_DB_UP, right: 0.0 });
        assert_eq!(PanLaw::ConstantPower.gains(Pan::HARD_RIGHT), Gains { left: 0.0, right: THREE_DB_UP });
    }

    #[test]
    fn an_instrument_keeps_the_power_it_has_at_centre_wherever_it_is_panned() {
        for pan in across_the_range() {
            let Gains { left, right } = PanLaw::ConstantPower.gains(pan);
            assert!((left * left + right * right - POWER_AT_CENTRE).abs() < ROUNDING, "{pan:?}: {left} and {right}");
        }
    }

    #[test]
    fn the_two_sides_mirror_each_other() {
        for pan in across_the_range() {
            let Pan(towards_the_right) = pan;
            let mirrored = PanLaw::ConstantPower.gains(Pan::new(-towards_the_right));
            let gains = PanLaw::ConstantPower.gains(pan);
            assert_eq!((gains.left, gains.right), (mirrored.right, mirrored.left), "{pan:?}");
        }
    }

    #[test]
    fn a_balanced_track_keeps_its_near_side_as_recorded_and_turns_the_far_side_down_to_silence_at_the_hard_side() {
        assert_eq!(PanLaw::Balance.gains(Pan::HARD_RIGHT), Gains { left: 0.0, right: AS_RECORDED });
        assert_eq!(PanLaw::Balance.gains(Pan::HARD_LEFT), Gains { left: AS_RECORDED, right: 0.0 });
        let towards_the_right = PanLaw::Balance.gains(Pan::new(0.5));
        assert_eq!(towards_the_right.right, AS_RECORDED);
        assert!(0.0 < towards_the_right.left && towards_the_right.left < AS_RECORDED, "{towards_the_right:?}");
    }

    #[test]
    fn the_far_side_falls_steadily_as_a_track_is_panned_away_from_it() {
        let far_sides: Vec<f32> = across_the_range().map(|pan| PanLaw::Balance.gains(pan).left).collect();
        assert!(far_sides.windows(2).all(|pair| pair[1] <= pair[0]), "{far_sides:?}");
    }

    #[test]
    fn a_pan_beyond_a_hard_side_is_held_at_it() {
        assert_eq!(Pan::new(-3.0), Pan::HARD_LEFT);
        assert_eq!(Pan::new(1.5), Pan::HARD_RIGHT);
    }
}
