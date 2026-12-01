use crate::stereo::Stereo;

pub trait Effect: Send {
    fn process(&mut self, audio: &mut [Stereo]);
    fn reset(&mut self);
}

pub(crate) fn through<E: Effect + ?Sized>(effect: &mut E, frame: Stereo) -> Stereo {
    let mut heard = frame;
    effect.process(std::slice::from_mut(&mut heard));
    heard
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stereo::bits_of;

    const SIDES: [f32; 11] =
        [0.0, -0.0, f32::MIN_POSITIVE, 1.0e-30, 0.3, 1.0, -1.0, 4.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
    const TURNED_OVER: f32 = -1.0;
    const FRAMES_CHANGED_BY_TURNING_OVER: [Stereo; 2] = [Stereo { left: 0.3, right: -1.0 }, Stereo { left: 4.0, right: 1.0e-30 }];

    struct DoesNothing;

    impl Effect for DoesNothing {
        fn process(&mut self, _audio: &mut [Stereo]) {}
        fn reset(&mut self) {}
    }

    struct TurnsOver;

    impl Effect for TurnsOver {
        fn process(&mut self, audio: &mut [Stereo]) {
            for frame in audio {
                *frame = *frame * TURNED_OVER;
            }
        }
        fn reset(&mut self) {}
    }

    fn every_pairing_of_sides() -> Vec<Stereo> {
        SIDES.iter().flat_map(|&left| SIDES.iter().map(move |&right| Stereo { left, right })).collect()
    }

    #[test]
    fn through_an_effect_that_does_nothing_each_frame_comes_back_exactly() {
        let effect: &mut dyn Effect = &mut DoesNothing;
        for frame in every_pairing_of_sides() {
            assert_eq!(bits_of(&[through(effect, frame)]), bits_of(&[frame]));
        }
    }

    #[test]
    fn through_puts_the_frame_through_the_effect() {
        let mut effect = TurnsOver;
        for frame in FRAMES_CHANGED_BY_TURNING_OVER {
            assert_eq!(through(&mut effect, frame), frame * TURNED_OVER);
        }
    }
}
