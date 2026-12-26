use crate::knobs::{EffectPlace, Knobs};
use crate::stereo::Stereo;
use crate::transport::Transport;

pub trait Effect: Send {
    fn told(&mut self, _now: Transport) {}
    fn will_process(&mut self, _audio: &[Stereo]) {}
    fn will_process_following(&mut self, audio: &[Stereo], _knobs: Knobs<'_>) {
        self.will_process(audio);
    }
    fn process(&mut self, audio: &mut [Stereo]);
    fn process_following(&mut self, audio: &mut [Stereo], _knobs: Knobs<'_>) {
        self.process(audio);
    }
    fn reset(&mut self);
    fn latency_frames(&self) -> u32;
    fn placed(&self) -> Option<&EffectPlace> {
        None
    }
    fn rings_on_after_its_track_is_deleted(&self) -> bool {
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScaledAndRaised {
    pub scaled_by: f32,
    pub then_raised_by: f32,
}

impl Effect for ScaledAndRaised {
    fn process(&mut self, audio: &mut [Stereo]) {
        for frame in audio {
            *frame = *frame * self.scaled_by + Stereo::centred(self.then_raised_by);
        }
    }

    fn reset(&mut self) {}

    fn latency_frames(&self) -> u32 {
        0
    }
}

pub struct HeardLater {
    line: Vec<Stereo>,
    next: usize,
}

impl HeardLater {
    pub fn by(frames: usize) -> HeardLater {
        HeardLater { line: vec![Stereo::SILENCE; frames], next: 0 }
    }
}

impl Effect for HeardLater {
    fn process(&mut self, audio: &mut [Stereo]) {
        if self.line.is_empty() {
            return;
        }
        for frame in audio {
            *frame = std::mem::replace(&mut self.line[self.next], *frame);
            self.next = (self.next + 1) % self.line.len();
        }
    }

    fn reset(&mut self) {
        self.line.fill(Stereo::SILENCE);
    }

    fn latency_frames(&self) -> u32 {
        u32::try_from(self.line.len()).unwrap_or(u32::MAX)
    }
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
        fn latency_frames(&self) -> u32 {
            0
        }
    }

    struct TurnsOver;

    impl Effect for TurnsOver {
        fn process(&mut self, audio: &mut [Stereo]) {
            for frame in audio {
                *frame = *frame * TURNED_OVER;
            }
        }
        fn reset(&mut self) {}
        fn latency_frames(&self) -> u32 {
            0
        }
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
    fn the_test_effect_scales_each_side_then_raises_it() {
        let mut effect = ScaledAndRaised { scaled_by: 0.5, then_raised_by: 0.25 };
        let mut audio = [Stereo { left: 1.0, right: -1.0 }, Stereo::SILENCE];
        effect.process(&mut audio);
        assert_eq!(audio, [Stereo { left: 0.75, right: -0.25 }, Stereo::centred(0.25)]);
    }

    #[test]
    fn the_test_effect_heard_later_plays_each_frame_its_latency_later_whatever_the_runs() {
        let mut later = HeardLater::by(3);
        let mut first = [1.0, 2.0].map(Stereo::centred);
        let mut then = [3.0, 4.0, 5.0, 6.0].map(Stereo::centred);
        later.process(&mut first);
        later.process(&mut then);
        assert_eq!(later.latency_frames(), 3);
        assert_eq!([first.as_slice(), then.as_slice()].concat(), [0.0, 0.0, 0.0, 1.0, 2.0, 3.0].map(Stereo::centred));
    }

    #[test]
    fn through_puts_the_frame_through_the_effect() {
        let mut effect = TurnsOver;
        for frame in FRAMES_CHANGED_BY_TURNING_OVER {
            assert_eq!(through(&mut effect, frame), frame * TURNED_OVER);
        }
    }
}
