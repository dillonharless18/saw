use crate::stereo::{FULL_SCALE, Stereo};

const UNITY: f32 = 1.0;
const NO_REDUCTION: f32 = 0.0;
const RELEASE_SECONDS: f32 = 0.1;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limiter {
    reduction: f32,
    reduction_kept_each_frame: f32,
}

impl Limiter {
    pub fn new(sample_rate: u32) -> Self {
        Self { reduction: NO_REDUCTION, reduction_kept_each_frame: (-1.0 / (RELEASE_SECONDS * sample_rate as f32)).exp() }
    }

    pub fn meeting(self, mix: Stereo) -> Limiter {
        Limiter { reduction: self.released().max(reduction_holding_at_full_scale(mix)), ..self }
    }

    pub fn applied_to(self, mix: Stereo) -> Stereo {
        mix * self.gain()
    }

    pub fn hearing(self, mix: Stereo) -> (Limiter, Stereo) {
        let limiter = self.meeting(mix);
        (limiter, limiter.applied_to(mix))
    }

    fn gain(self) -> f32 {
        UNITY - self.reduction
    }

    fn released(self) -> f32 {
        let reduction = self.reduction * self.reduction_kept_each_frame;
        if UNITY - reduction == UNITY { NO_REDUCTION } else { reduction }
    }
}

fn reduction_holding_at_full_scale(mix: Stereo) -> f32 {
    UNITY - (FULL_SCALE / louder_side(mix)).min(UNITY)
}

fn louder_side(mix: Stereo) -> f32 {
    [mix.left, mix.right].into_iter().filter(|side| side.is_finite()).fold(0.0, |louder, side| louder.max(side.abs()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RATE: u32 = 48_000;
    const RELEASED_WITHIN_TWO_SECONDS: usize = 2 * SAMPLE_RATE as usize;
    const TWICE_FULL_SCALE: Stereo = Stereo { left: 2.0, right: -0.5 };
    const REDUCTION_HOLDING_TWICE_FULL_SCALE: f32 = 0.5;

    fn fresh() -> Limiter {
        Limiter::new(SAMPLE_RATE)
    }

    fn heard(limiter: Limiter, mix: Stereo) -> (Limiter, Stereo) {
        let limiter = limiter.meeting(mix);
        (limiter, limiter.applied_to(mix))
    }

    fn after_frames_of_silence(mut limiter: Limiter, frames: usize) -> Limiter {
        for _ in 0..frames {
            limiter = limiter.meeting(Stereo::SILENCE);
        }
        limiter
    }

    #[test]
    fn a_frame_within_full_scale_passes_exactly_as_it_is() {
        for side in [0.0, 0.3, -0.999_999_94, 1.0, -1.0, f32::MIN_POSITIVE, 1.0e-30] {
            let mix = Stereo { left: side, right: -side / 3.0 };
            assert_eq!(heard(fresh(), mix), (fresh(), mix));
        }
    }

    #[test]
    fn a_frame_over_full_scale_is_brought_to_full_scale_at_once_with_both_sides_by_the_same_gain() {
        let (_, limited) = heard(fresh(), TWICE_FULL_SCALE);
        assert_eq!(limited, Stereo { left: 1.0, right: -0.25 });
    }

    #[test]
    fn after_a_loud_frame_the_gain_climbs_back_never_falling_and_reaches_exactly_unity() {
        let mut limiter = fresh().meeting(TWICE_FULL_SCALE);
        let mut frames = 0;
        while limiter.gain() < UNITY {
            let next = limiter.meeting(Stereo::SILENCE);
            assert!(next.gain() >= limiter.gain(), "the gain never falls back, from {} after {frames}", limiter.gain());
            limiter = next;
            frames += 1;
            assert!(frames < RELEASED_WITHIN_TWO_SECONDS, "the gain is back at unity within two seconds");
        }
        assert_eq!(limiter, fresh());
    }

    #[test]
    fn the_release_takes_back_about_two_thirds_of_the_reduction_in_its_tenth_of_a_second() {
        let limiter = after_frames_of_silence(fresh().meeting(TWICE_FULL_SCALE), SAMPLE_RATE as usize / 10);
        let left_of_the_reduction = (UNITY - limiter.gain()) / REDUCTION_HOLDING_TWICE_FULL_SCALE;
        assert!((left_of_the_reduction - (-1.0f32).exp()).abs() < 1e-3, "{left_of_the_reduction} of the reduction left");
    }

    #[test]
    fn a_louder_frame_while_releasing_pulls_the_gain_further_and_a_quieter_one_leaves_the_release_alone() {
        let releasing = after_frames_of_silence(fresh().meeting(TWICE_FULL_SCALE), 100);
        let (_, louder) = heard(releasing, Stereo::centred(4.0));
        assert_eq!(louder, Stereo::centred(1.0));
        let quieter = Stereo::centred(1.5);
        assert!(releasing.gain() * 1.5 < FULL_SCALE);
        assert_eq!(releasing.meeting(quieter), releasing.meeting(Stereo::SILENCE));
    }

    #[test]
    fn a_side_that_is_not_a_finite_number_leaves_the_gain_where_it_was() {
        for side in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(fresh().meeting(Stereo { left: side, right: 0.5 }), fresh());
            assert_eq!(fresh().meeting(Stereo { left: 0.5, right: side }), fresh());
        }
        let releasing = fresh().meeting(TWICE_FULL_SCALE);
        assert_eq!(releasing.meeting(Stereo::centred(f32::NAN)), releasing.meeting(Stereo::SILENCE));
    }
}
