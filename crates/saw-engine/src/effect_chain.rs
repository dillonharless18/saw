use crate::effect::Effect;
use crate::instrument::MOST_FRAMES_A_BLOCK;
use crate::stereo::Stereo;
use crate::strips::StripLevels;

pub const MOST_FRAMES_A_RUN: usize = MOST_FRAMES_A_BLOCK;

pub struct EffectChain {
    track: u32,
    effects: Vec<Box<dyn Effect>>,
    run: [Stereo; MOST_FRAMES_A_RUN],
    levels: [StripLevels; MOST_FRAMES_A_RUN],
}

impl EffectChain {
    pub fn new(track: u32, effects: Vec<Box<dyn Effect>>) -> Box<EffectChain> {
        Box::new(EffectChain { track, effects, run: [Stereo::SILENCE; MOST_FRAMES_A_RUN], levels: [StripLevels::SILENT; MOST_FRAMES_A_RUN] })
    }

    pub fn track(&self) -> u32 {
        self.track
    }

    pub fn take(&mut self, at: usize, dry: Stereo, levels: StripLevels) {
        self.run[at] = dry;
        self.levels[at] = levels;
    }

    pub fn work(&mut self, frames: usize) {
        let run = &mut self.run[..frames];
        for effect in &mut self.effects {
            effect.process(run);
        }
    }

    pub fn heard(&self, at: usize) -> Stereo {
        self.levels[at].heard(self.run[at])
    }

    pub fn sent(&self, at: usize) -> f32 {
        self.levels[at].sent(self.run[at])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::ScaledAndRaised;
    use crate::gains::Gains;

    const TRACK: u32 = 3;
    const SIDES_APART: Stereo = Stereo { left: 0.5, right: -0.25 };
    const PANNED_LEFT: StripLevels = StripLevels { gains: Gains { left: 1.0, right: 0.5 }, send: 0.25 };

    fn halved_then_raised() -> Vec<Box<dyn Effect>> {
        vec![Box::new(ScaledAndRaised { scaled_by: 0.5, then_raised_by: 0.0 }), Box::new(ScaledAndRaised { scaled_by: 1.0, then_raised_by: 0.25 })]
    }

    #[test]
    fn a_frame_taken_is_heard_and_sent_at_the_levels_taken_with_it_after_the_effects_work_on_the_run() {
        let mut chain = EffectChain::new(TRACK, halved_then_raised());
        chain.take(0, SIDES_APART, PANNED_LEFT);
        chain.take(1, Stereo::SILENCE, StripLevels::SILENT);
        chain.work(2);

        let worked = Stereo { left: 0.5, right: 0.125 };
        assert_eq!(chain.heard(0), PANNED_LEFT.heard(worked));
        assert_eq!(chain.sent(0), PANNED_LEFT.sent(worked));
        assert_eq!(chain.heard(1), Stereo::SILENCE);
    }

    #[test]
    fn the_effects_work_only_the_frames_of_the_run() {
        let mut chain = EffectChain::new(TRACK, halved_then_raised());
        chain.take(0, SIDES_APART, StripLevels::UNITY);
        chain.take(1, SIDES_APART, StripLevels::UNITY);
        chain.work(1);

        assert_eq!(chain.heard(1), SIDES_APART);
        assert_eq!(chain.track(), TRACK);
    }
}
