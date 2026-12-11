use crate::cycle::Cycle;
use crate::effect::Effect;
use crate::instrument::MOST_FRAMES_A_BLOCK;
use crate::sources::Sources;
use crate::stereo::Stereo;
use crate::strips::StripLevels;

pub const MOST_FRAMES_A_RUN: usize = MOST_FRAMES_A_BLOCK;

pub struct WorkedAhead<'a> {
    pub track: u32,
    pub sources: &'a mut Sources,
    pub at: u64,
}

pub struct EffectChain {
    track: u32,
    effects: Vec<Box<dyn Effect>>,
    latency: u64,
    ahead: Option<Sources>,
    run: [Stereo; MOST_FRAMES_A_RUN],
    levels: [StripLevels; MOST_FRAMES_A_RUN],
}

impl EffectChain {
    pub fn new(track: u32, effects: Vec<Box<dyn Effect>>, sample_rate: u32) -> Box<EffectChain> {
        let latency = latency_of(&effects);
        let ahead = (latency > 0).then(|| Sources::new(sample_rate));
        Box::new(EffectChain { track, effects, latency, ahead, run: [Stereo::SILENCE; MOST_FRAMES_A_RUN], levels: [StripLevels::SILENT; MOST_FRAMES_A_RUN] })
    }

    pub fn track(&self) -> u32 {
        self.track
    }

    pub fn latency(&self) -> u64 {
        self.latency
    }

    pub fn works_ahead_of(&self, track: u32) -> bool {
        self.track == track && self.ahead.is_some()
    }

    pub fn sources_ahead(&mut self) -> Option<&mut Sources> {
        self.ahead.as_mut()
    }

    pub fn worked_ahead_of(&mut self, frame: u64, cycle: Cycle) -> Option<WorkedAhead<'_>> {
        let at = cycle.heard_ahead(frame, self.latency);
        self.ahead.as_mut().map(|sources| WorkedAhead { track: self.track, sources, at })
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

fn latency_of(effects: &[Box<dyn Effect>]) -> u64 {
    effects.iter().map(|effect| u64::from(effect.latency_frames())).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::{HeardLater, ScaledAndRaised};
    use crate::gains::Gains;

    const TRACK: u32 = 3;
    const SAMPLE_RATE: u32 = 48_000;
    const SIDES_APART: Stereo = Stereo { left: 0.5, right: -0.25 };
    const PANNED_LEFT: StripLevels = StripLevels { gains: Gains { left: 1.0, right: 0.5 }, send: 0.25 };

    fn halved_then_raised() -> Vec<Box<dyn Effect>> {
        vec![Box::new(ScaledAndRaised { scaled_by: 0.5, then_raised_by: 0.0 }), Box::new(ScaledAndRaised { scaled_by: 1.0, then_raised_by: 0.25 })]
    }

    #[test]
    fn a_frame_taken_is_heard_and_sent_at_the_levels_taken_with_it_after_the_effects_work_on_the_run() {
        let mut chain = EffectChain::new(TRACK, halved_then_raised(), SAMPLE_RATE);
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
        let mut chain = EffectChain::new(TRACK, halved_then_raised(), SAMPLE_RATE);
        chain.take(0, SIDES_APART, StripLevels::UNITY);
        chain.take(1, SIDES_APART, StripLevels::UNITY);
        chain.work(1);

        assert_eq!(chain.heard(1), SIDES_APART);
        assert_eq!(chain.track(), TRACK);
    }

    #[test]
    fn a_chains_latency_is_its_effects_together_and_only_a_latent_chain_works_its_track_ahead() {
        let latent: Vec<Box<dyn Effect>> = vec![Box::new(HeardLater::by(10)), Box::new(ScaledAndRaised { scaled_by: 1.0, then_raised_by: 0.0 }), Box::new(HeardLater::by(5))];
        let latent = EffectChain::new(TRACK, latent, SAMPLE_RATE);
        let not_latent = EffectChain::new(TRACK, halved_then_raised(), SAMPLE_RATE);

        assert_eq!((latent.latency(), not_latent.latency()), (15, 0));
        assert!(latent.works_ahead_of(TRACK) && !latent.works_ahead_of(TRACK + 1));
        assert!(!not_latent.works_ahead_of(TRACK));
    }

    #[test]
    fn a_latent_chain_works_ahead_by_its_latency_but_never_past_a_cycles_last_frame() {
        let latent: Vec<Box<dyn Effect>> = vec![Box::new(HeardLater::by(100))];
        let mut chain = EffectChain::new(TRACK, latent, SAMPLE_RATE);

        let ahead_at = |chain: &mut EffectChain, frame, cycle| chain.worked_ahead_of(frame, cycle).map(|ahead| (ahead.track, ahead.at));
        assert_eq!(ahead_at(&mut chain, 1_000, Cycle::OFF), Some((TRACK, 1_100)));
        assert_eq!(ahead_at(&mut chain, 1_950, Cycle::between(0, 2_000)), Some((TRACK, 1_999)));
    }
}
