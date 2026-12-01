use crate::effect::Effect;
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

impl Effect for Limiter {
    fn process(&mut self, audio: &mut [Stereo]) {
        for frame in audio {
            (*self, *frame) = self.hearing(*frame);
        }
    }

    fn reset(&mut self) {
        self.reduction = NO_REDUCTION;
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
    use crate::effect::through;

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

    const A_BLOCK_RISING_THEN_RELEASING: [Stereo; 6] = [
        Stereo { left: 0.5, right: -0.25 },
        TWICE_FULL_SCALE,
        Stereo { left: -0.75, right: 0.9 },
        Stereo::SILENCE,
        Stereo { left: 3.0, right: f32::NAN },
        Stereo { left: FULL_SCALE, right: FULL_SCALE },
    ];
    const ANOTHER_SAMPLE_RATE: u32 = 44_100;
    const FRAMES_INTO_THE_RELEASE: usize = 100;

    fn heard_frame_by_frame(limiter: Limiter, audio: &[Stereo]) -> (Limiter, Vec<Stereo>) {
        audio.iter().fold((limiter, Vec::new()), |(limiter, mut heard), &mix| {
            let (limiter, out) = limiter.hearing(mix);
            heard.push(out);
            (limiter, heard)
        })
    }

    fn processed(mut limiter: Limiter, audio: &[Stereo]) -> (Limiter, Vec<Stereo>) {
        let mut audio = audio.to_vec();
        limiter.process(&mut audio);
        (limiter, audio)
    }

    fn bits(audio: &[Stereo]) -> Vec<(u32, u32)> {
        audio.iter().map(|frame| (frame.left.to_bits(), frame.right.to_bits())).collect()
    }

    #[test]
    fn as_an_effect_a_block_processed_in_place_is_heard_frame_for_frame_as_by_its_pure_step() {
        let (by_step, heard) = heard_frame_by_frame(fresh(), &A_BLOCK_RISING_THEN_RELEASING);
        let (in_place, processed) = processed(fresh(), &A_BLOCK_RISING_THEN_RELEASING);
        assert_eq!(in_place, by_step);
        assert_eq!(bits(&processed), bits(&heard));
    }

    #[test]
    fn as_an_effect_a_block_split_anywhere_is_heard_as_the_whole_block() {
        let (whole, heard) = processed(fresh(), &A_BLOCK_RISING_THEN_RELEASING);
        for at in 0..=A_BLOCK_RISING_THEN_RELEASING.len() {
            let (before, after) = A_BLOCK_RISING_THEN_RELEASING.split_at(at);
            let (part_way, mut split) = processed(fresh(), before);
            let (end, rest) = processed(part_way, after);
            split.extend(rest);
            assert_eq!(end, whole, "split at {at}");
            assert_eq!(bits(&split), bits(&heard), "split at {at}");
        }
    }

    #[test]
    fn as_an_effect_a_reset_while_releasing_gives_back_a_fresh_limiter() {
        let mut limiter = after_frames_of_silence(fresh().meeting(TWICE_FULL_SCALE), FRAMES_INTO_THE_RELEASE);
        assert_ne!(limiter, fresh());
        limiter.reset();
        assert_eq!(limiter, fresh());
    }

    #[test]
    fn as_an_effect_a_reset_keeps_the_release_made_for_its_sample_rate() {
        let mut limiter = Limiter::new(ANOTHER_SAMPLE_RATE).meeting(TWICE_FULL_SCALE);
        limiter.reset();
        assert_eq!(limiter, Limiter::new(ANOTHER_SAMPLE_RATE));
    }

    #[test]
    fn through_the_limiter_a_frame_is_heard_as_by_its_pure_step() {
        let releasing = after_frames_of_silence(fresh().meeting(TWICE_FULL_SCALE), FRAMES_INTO_THE_RELEASE);
        for mix in A_BLOCK_RISING_THEN_RELEASING {
            let (by_step, heard) = releasing.hearing(mix);
            let mut limiter = releasing;
            let out = through(&mut limiter, mix);
            assert_eq!(limiter, by_step);
            assert_eq!(bits(&[out]), bits(&[heard]));
        }
    }
}
