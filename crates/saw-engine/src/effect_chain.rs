use crate::cycle::Cycle;
use crate::effect::Effect;
use crate::instrument::MOST_FRAMES_A_BLOCK;
use crate::sources::Sources;
use crate::stereo::Stereo;
use crate::strips::StripLevels;
use crate::{FADE_SECONDS, faded_towards};

pub const MOST_FRAMES_A_RUN: usize = MOST_FRAMES_A_BLOCK;

pub struct WorkedAhead<'a> {
    pub track: u32,
    pub sources: &'a mut Sources,
    pub at: u64,
}

const ON: f32 = 1.0;
const OFF: f32 = 0.0;

struct Switched {
    effect: Box<dyn Effect>,
    late: Vec<Stereo>,
    next_late: usize,
    on: bool,
    heard: f32,
}

impl Switched {
    fn new(effect: Box<dyn Effect>, on: bool) -> Switched {
        let late = vec![Stereo::SILENCE; effect.latency_frames() as usize];
        Switched { effect, late, next_late: 0, on, heard: if on { ON } else { OFF } }
    }

    fn as_late_as_the_effect(&mut self, dry: &mut [Stereo]) {
        if self.late.is_empty() {
            return;
        }
        for frame in dry {
            *frame = std::mem::replace(&mut self.late[self.next_late], *frame);
            self.next_late = (self.next_late + 1) % self.late.len();
        }
    }

    fn work(&mut self, run: &mut [Stereo], dry: &mut [Stereo], fade_step: f32) {
        dry.copy_from_slice(run);
        self.as_late_as_the_effect(dry);
        let target = if self.on { ON } else { OFF };
        match (self.heard, target) {
            (ON, ON) => self.effect.process(run),
            (OFF, OFF) => run.copy_from_slice(dry),
            _ => {
                self.effect.process(run);
                for (worked, dry) in run.iter_mut().zip(dry.iter()) {
                    self.heard = faded_towards(self.heard, target, fade_step);
                    *worked = *worked * self.heard + *dry * (ON - self.heard);
                }
            }
        }
    }
}

pub struct EffectChain {
    track: u32,
    effects: Vec<Switched>,
    latency: u64,
    ahead: Option<Sources>,
    fade_step: f32,
    run: [Stereo; MOST_FRAMES_A_RUN],
    dry: [Stereo; MOST_FRAMES_A_RUN],
    levels: [StripLevels; MOST_FRAMES_A_RUN],
}

impl EffectChain {
    pub fn new(track: u32, effects: Vec<Box<dyn Effect>>, on: &[bool], sample_rate: u32) -> Box<EffectChain> {
        let latency = latency_of(&effects);
        let ahead = (latency > 0).then(|| Sources::new(sample_rate));
        let effects = effects.into_iter().enumerate().map(|(place, effect)| Switched::new(effect, on.get(place).copied().unwrap_or(true))).collect();
        Box::new(EffectChain {
            track,
            effects,
            latency,
            ahead,
            fade_step: ON / (FADE_SECONDS * sample_rate as f32),
            run: [Stereo::SILENCE; MOST_FRAMES_A_RUN],
            dry: [Stereo::SILENCE; MOST_FRAMES_A_RUN],
            levels: [StripLevels::SILENT; MOST_FRAMES_A_RUN],
        })
    }

    pub fn switch(&mut self, place: usize, on: bool) {
        if let Some(switched) = self.effects.get_mut(place) {
            switched.on = on;
        }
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
        let (run, dry) = (&mut self.run[..frames], &mut self.dry[..frames]);
        for switched in &mut self.effects {
            switched.work(run, dry, self.fade_step);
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
        let mut chain = EffectChain::new(TRACK, halved_then_raised(), &[], SAMPLE_RATE);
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
        let mut chain = EffectChain::new(TRACK, halved_then_raised(), &[], SAMPLE_RATE);
        chain.take(0, SIDES_APART, StripLevels::UNITY);
        chain.take(1, SIDES_APART, StripLevels::UNITY);
        chain.work(1);

        assert_eq!(chain.heard(1), SIDES_APART);
        assert_eq!(chain.track(), TRACK);
    }

    #[test]
    fn a_chains_latency_is_its_effects_together_and_only_a_latent_chain_works_its_track_ahead() {
        let latent: Vec<Box<dyn Effect>> = vec![Box::new(HeardLater::by(10)), Box::new(ScaledAndRaised { scaled_by: 1.0, then_raised_by: 0.0 }), Box::new(HeardLater::by(5))];
        let latent = EffectChain::new(TRACK, latent, &[], SAMPLE_RATE);
        let not_latent = EffectChain::new(TRACK, halved_then_raised(), &[], SAMPLE_RATE);

        assert_eq!((latent.latency(), not_latent.latency()), (15, 0));
        assert!(latent.works_ahead_of(TRACK) && !latent.works_ahead_of(TRACK + 1));
        assert!(!not_latent.works_ahead_of(TRACK));
    }

    #[test]
    fn a_latent_chain_works_ahead_by_its_latency_but_never_past_a_cycles_last_frame() {
        let latent: Vec<Box<dyn Effect>> = vec![Box::new(HeardLater::by(100))];
        let mut chain = EffectChain::new(TRACK, latent, &[], SAMPLE_RATE);

        let ahead_at = |chain: &mut EffectChain, frame, cycle| chain.worked_ahead_of(frame, cycle).map(|ahead| (ahead.track, ahead.at));
        assert_eq!(ahead_at(&mut chain, 1_000, Cycle::OFF), Some((TRACK, 1_100)));
        assert_eq!(ahead_at(&mut chain, 1_950, Cycle::between(0, 2_000)), Some((TRACK, 1_999)));
    }

    const FADE_FRAMES: usize = 960;
    const RUN: usize = 64;

    fn a_run_of(chain: &mut EffectChain, sample: f32) -> Vec<f32> {
        for at in 0..RUN {
            chain.take(at, Stereo::centred(sample), StripLevels::UNITY);
        }
        chain.work(RUN);
        (0..RUN).map(|at| chain.heard(at).left).collect()
    }

    fn runs_of(chain: &mut EffectChain, sample: f32, runs: usize) -> Vec<f32> {
        (0..runs).flat_map(|_| a_run_of(chain, sample)).collect()
    }

    #[test]
    fn an_effect_started_off_is_not_worked_and_the_chain_is_heard_dry() {
        let mut chain = EffectChain::new(TRACK, halved_then_raised(), &[false, true], SAMPLE_RATE);

        assert!(a_run_of(&mut chain, 1.0).iter().all(|&heard| heard == 1.25));
    }

    #[test]
    fn an_effect_switched_off_keeps_its_latency_so_the_chain_is_heard_as_late_as_before() {
        let latent: Vec<Box<dyn Effect>> = vec![Box::new(HeardLater::by(100)), Box::new(ScaledAndRaised { scaled_by: 0.5, then_raised_by: 0.0 })];
        let mut chain = EffectChain::new(TRACK, latent, &[false, true], SAMPLE_RATE);

        let heard = runs_of(&mut chain, 1.0, 3);

        assert_eq!(chain.latency(), 100);
        assert!(heard[..100].iter().all(|&heard| heard == 0.0) && heard[100..].iter().all(|&heard| heard == 0.5), "{heard:?}");
    }

    #[test]
    fn an_effect_switched_off_fades_out_over_the_engines_fade_with_no_jump_and_then_is_heard_dry() {
        let mut chain = EffectChain::new(TRACK, halved_then_raised(), &[true, true], SAMPLE_RATE);
        assert_eq!(a_run_of(&mut chain, 1.0)[0], 0.75);

        chain.switch(0, false);
        let heard = runs_of(&mut chain, 1.0, FADE_FRAMES / RUN + 2);

        let most_a_frame = heard.windows(2).map(|two| (two[1] - two[0]).abs()).fold(0.0, f32::max);
        assert!(most_a_frame <= 0.5 / FADE_FRAMES as f32 + 1e-6, "{most_a_frame}");
        assert!(heard[FADE_FRAMES - 2] < 1.25 && heard[FADE_FRAMES + 2..].iter().all(|&heard| heard == 1.25), "{heard:?}");
        chain.switch(0, true);
        let back = runs_of(&mut chain, 1.0, FADE_FRAMES / RUN + 2);
        assert!(back[FADE_FRAMES + 2..].iter().all(|&heard| heard == 0.75), "{back:?}");
    }

    #[test]
    fn switching_an_effect_in_no_such_place_changes_nothing() {
        let mut chain = EffectChain::new(TRACK, halved_then_raised(), &[], SAMPLE_RATE);

        chain.switch(2, false);

        assert!(a_run_of(&mut chain, 1.0).iter().all(|&heard| heard == 0.75));
    }
}
