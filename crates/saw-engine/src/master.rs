use crate::effect::through;
use crate::gains::{glided, level_glide};
use crate::limiter::Limiter;
use crate::stereo::Stereo;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MasterBus {
    gain: f32,
    glide: f32,
    limiter: Limiter,
}

impl MasterBus {
    pub const LEVEL_AS_WRITTEN: f32 = 1.0;

    pub fn new(sample_rate: u32) -> Self {
        Self { gain: Self::LEVEL_AS_WRITTEN, glide: level_glide(sample_rate), limiter: Limiter::new(sample_rate) }
    }

    pub fn settled_at(self, level: f32) -> Self {
        Self { gain: level, ..self }
    }

    pub fn carrying(self, strips: Stereo, beside_the_strips: Stereo, level: f32) -> (MasterBus, Carried) {
        let gain = glided(self.gain, level, self.glide);
        let into_the_limiter = (strips + beside_the_strips) * gain;
        let mut limiter = self.limiter;
        let heard = through(&mut limiter, into_the_limiter).within_full_scale();
        (MasterBus { gain, limiter, ..self }, Carried { into_the_limiter, heard })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Carried {
    pub into_the_limiter: Stereo,
    pub heard: Stereo,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gains::Gains;

    const SAMPLE_RATE: u32 = 48_000;
    const A_GLIDE: usize = SAMPLE_RATE as usize / 100;
    const SETTLED_AFTER_THE_GLIDE: usize = 15 * A_GLIDE;
    const HALF: f32 = 0.5;
    const SIDES_APART: Stereo = Stereo { left: 0.25, right: -0.75 };
    const PREVIEW: Stereo = Stereo { left: 0.125, right: 0.0625 };

    fn fresh() -> MasterBus {
        MasterBus::new(SAMPLE_RATE)
    }

    fn heard(bus: MasterBus, strips: Stereo, level: f32) -> Stereo {
        bus.carrying(strips, Stereo::SILENCE, level).1.heard
    }

    fn settled_at(level: f32) -> MasterBus {
        MasterBus { gain: level, ..fresh() }
    }

    #[test]
    fn at_its_level_as_written_the_bus_carries_the_sum_of_the_strips_exactly_on_each_side() {
        for strips in [SIDES_APART, Stereo::centred(1.0), Stereo { left: -1.0, right: f32::MIN_POSITIVE }, Stereo::SILENCE] {
            assert_eq!(fresh().carrying(strips, Stereo::SILENCE, MasterBus::LEVEL_AS_WRITTEN), (fresh(), Carried { into_the_limiter: strips, heard: strips }));
        }
    }

    #[test]
    fn the_master_gain_glides_like_a_strips_level_frame_by_frame() {
        let mut bus = fresh();
        let mut strip = Gains::UNITY;
        for frame in 0..SETTLED_AFTER_THE_GLIDE {
            strip = strip.glided_to(Gains::both(HALF), level_glide(SAMPLE_RATE));
            let (next, out) = bus.carrying(Stereo::centred(1.0), Stereo::SILENCE, HALF);
            assert_eq!(out.heard, Stereo::centred(1.0) * strip, "frame {frame}");
            bus = next;
        }
    }

    #[test]
    fn the_master_gain_gliding_to_silence_arrives_there() {
        let bus = (0..SETTLED_AFTER_THE_GLIDE).fold(fresh(), |bus, _| bus.carrying(Stereo::SILENCE, Stereo::SILENCE, 0.0).0);
        assert_eq!(heard(bus, SIDES_APART, 0.0), Stereo::SILENCE);
    }

    #[test]
    fn the_master_gain_scales_both_sides_of_the_strips_alike() {
        assert_eq!(heard(settled_at(HALF), SIDES_APART, HALF), SIDES_APART * HALF);
    }

    #[test]
    fn the_pad_preview_joins_the_strips_before_the_master_gain_and_is_turned_down_with_them() {
        assert_eq!(fresh().carrying(SIDES_APART, PREVIEW, MasterBus::LEVEL_AS_WRITTEN).1.heard, SIDES_APART + PREVIEW);
        assert_eq!(settled_at(HALF).carrying(SIDES_APART, PREVIEW, HALF).1.heard, (SIDES_APART + PREVIEW) * HALF);
        assert_eq!(settled_at(0.0).carrying(SIDES_APART, PREVIEW, 0.0).1.heard, Stereo::SILENCE);
    }

    #[test]
    fn a_settled_bus_carries_at_the_level_it_settled_at_from_its_first_frame() {
        assert_eq!(fresh().settled_at(HALF), settled_at(HALF));
        assert_eq!(heard(fresh().settled_at(HALF), SIDES_APART, HALF), SIDES_APART * HALF);
    }

    #[test]
    fn the_limiter_meets_the_strips_after_the_master_gain() {
        let halved = settled_at(HALF);
        assert_eq!(heard(halved, Stereo::centred(1.5), HALF), Stereo::centred(0.75));
        assert_eq!(heard(halved, Stereo::centred(4.0), HALF), Stereo::centred(1.0));
    }

    #[test]
    fn a_sum_over_full_scale_with_the_preview_is_held_at_full_scale() {
        let (_, out) = fresh().carrying(Stereo::centred(0.75), Stereo::centred(0.75), MasterBus::LEVEL_AS_WRITTEN);
        assert_eq!(out.heard, Stereo::centred(1.0));
    }

    #[test]
    fn what_meets_the_limiter_is_the_mix_after_the_master_gain_past_full_scale_or_not() {
        let (_, out) = settled_at(HALF).carrying(Stereo::centred(3.5), Stereo::centred(0.5), HALF);
        assert_eq!(out.into_the_limiter, Stereo::centred(2.0));
        assert_eq!(out.heard, Stereo::centred(1.0));
    }

    #[test]
    fn a_side_that_is_not_a_finite_number_is_silenced_and_the_other_side_carried() {
        for side in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(heard(fresh(), Stereo { left: side, right: 0.5 }, MasterBus::LEVEL_AS_WRITTEN), Stereo { left: 0.0, right: 0.5 });
        }
    }
}
