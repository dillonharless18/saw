use crate::FADE_SECONDS;
use crate::cycle::Cycle;
use crate::effect_chain::EffectChain;
use crate::knobs::EffectsCurves;
use crate::route::SentAs;
use crate::sources::Sources;
use crate::stereo::Stereo;
use crate::strips::StripLevels;

pub const RINGING_OUT_AT_ONCE: usize = 64;
const QUIET: f32 = 1e-5;
const QUIET_PAST_ITS_LATENCY_SECONDS: u64 = 1;
const FED_NOTHING_AT_MOST_SECONDS: u64 = 30;
const FULL: f32 = 1.0;
const GONE: f32 = 0.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LetGo {
    quiet_long_enough: u64,
    fed_nothing_at_most: u64,
    fade_step: f32,
}

impl LetGo {
    pub fn for_a_chain_of_latency(latency: u64, sample_rate: u32) -> LetGo {
        let second = u64::from(sample_rate);
        LetGo {
            quiet_long_enough: latency + QUIET_PAST_ITS_LATENCY_SECONDS * second,
            fed_nothing_at_most: FED_NOTHING_AT_MOST_SECONDS * second,
            fade_step: FULL / (FADE_SECONDS * sample_rate as f32),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quieting {
    fed_nothing_for: u64,
    quiet_for: u64,
    level: f32,
}

impl Quieting {
    pub const JUST_LEFT: Quieting = Quieting { fed_nothing_for: 0, quiet_for: 0, level: FULL };

    pub fn after_a_run(self, frames: u64, fed: bool, heard: bool) -> Quieting {
        Quieting {
            fed_nothing_for: if fed { 0 } else { self.fed_nothing_for + frames },
            quiet_for: if fed || heard { 0 } else { self.quiet_for + frames },
            ..self
        }
    }

    pub fn next_frame(self, rule: LetGo) -> Quieting {
        let fading = self.fed_nothing_for >= rule.fed_nothing_at_most || self.level < FULL;
        let level = if fading { (self.level - rule.fade_step).max(GONE) } else { self.level };
        Quieting { level, ..self }
    }

    pub fn level(self) -> f32 {
        self.level
    }

    pub fn is_over(self, rule: LetGo) -> bool {
        self.quiet_for >= rule.quiet_long_enough || self.level == GONE
    }
}

pub fn rings_out_from(chain: &EffectChain, slot_now: impl Fn(u32) -> Option<usize>, slot_before: impl Fn(u32) -> Option<usize>) -> Option<usize> {
    let track = chain.track().filter(|_| chain.rings_on_after_its_track_is_deleted())?;
    slot_now(track).map_or_else(|| slot_before(track), |_| None)
}

fn is_heard(sample: Stereo) -> bool {
    sample.left.abs() > QUIET || sample.right.abs() > QUIET
}

pub struct RingingOut {
    chain: Box<EffectChain>,
    levels: StripLevels,
    sent_as: SentAs,
    rule: LetGo,
    quieting: Quieting,
    fed: bool,
}

impl RingingOut {
    pub fn new(chain: Box<EffectChain>, levels: StripLevels, sent_as: SentAs, sample_rate: u32) -> RingingOut {
        let rule = LetGo::for_a_chain_of_latency(chain.lead().max(chain.latency()), sample_rate);
        RingingOut { chain, levels, sent_as, rule, quieting: Quieting::JUST_LEFT, fed: false }
    }

    pub fn sent_as(&self) -> SentAs {
        self.sent_as
    }

    pub fn chain(&self) -> &EffectChain {
        &self.chain
    }

    pub fn chain_mut(&mut self) -> &mut EffectChain {
        &mut self.chain
    }

    pub fn into_chain(self) -> Box<EffectChain> {
        self.chain
    }

    pub fn take(&mut self, at: usize, dry: Stereo) {
        self.quieting = self.quieting.next_frame(self.rule);
        let levels = StripLevels { gains: self.levels.gains * self.quieting.level(), ..self.levels };
        self.chain.take(at, dry, levels);
        self.fed |= is_heard(dry);
    }

    pub fn adds(&mut self, at: usize, dry: Stereo) {
        self.chain.adds(at, dry);
        self.fed |= is_heard(dry);
    }

    pub fn work(&mut self, frames: usize, curves: &EffectsCurves) {
        self.chain.work(frames, curves);
    }

    pub fn sources_at(&mut self, frame: u64, cycle: Cycle) -> Option<(u64, &mut Sources)> {
        self.chain.sources_ringing_out_at(frame, cycle)
    }

    pub fn after_a_run(&mut self, frames: usize) {
        let heard = (0..frames).any(|at| is_heard(self.chain.heard(at)));
        self.quieting = self.quieting.after_a_run(frames as u64, std::mem::take(&mut self.fed), heard);
        self.chain.keeps_the_run(frames);
    }

    pub fn is_over(&self) -> bool {
        self.quieting.is_over(self.rule)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RATE: u32 = 48_000;
    const LATENCY: u64 = 300;
    const A_RUN: u64 = 512;

    fn rule() -> LetGo {
        LetGo::for_a_chain_of_latency(LATENCY, SAMPLE_RATE)
    }

    fn runs(from: Quieting, runs: u64, fed: bool, heard: bool) -> Quieting {
        (0..runs).fold(from, |quieting, _| quieting.after_a_run(A_RUN, fed, heard))
    }

    #[test]
    fn a_chain_is_let_go_once_fed_nothing_and_heard_quiet_for_its_latency_and_a_second() {
        let long_enough = (LATENCY + u64::from(SAMPLE_RATE)).div_ceil(A_RUN);
        assert!(!runs(Quieting::JUST_LEFT, long_enough - 1, false, false).is_over(rule()));
        assert!(runs(Quieting::JUST_LEFT, long_enough, false, false).is_over(rule()));
    }

    #[test]
    fn feeding_it_or_hearing_it_starts_the_quiet_again() {
        let nearly = runs(Quieting::JUST_LEFT, 90, false, false);
        assert_eq!(nearly.after_a_run(A_RUN, true, false).quiet_for, 0);
        assert_eq!(nearly.after_a_run(A_RUN, false, true).quiet_for, 0);
        assert_eq!(nearly.after_a_run(A_RUN, false, true).fed_nothing_for, nearly.fed_nothing_for + A_RUN);
    }

    fn fed_nothing_for_thirty_seconds_and_still_heard() -> Quieting {
        runs(Quieting::JUST_LEFT, (FED_NOTHING_AT_MOST_SECONDS * u64::from(SAMPLE_RATE)).div_ceil(A_RUN), false, true)
    }

    #[test]
    fn a_chain_that_never_falls_quiet_is_heard_in_full_until_fed_nothing_for_thirty_seconds() {
        let just_before = runs(Quieting::JUST_LEFT, (FED_NOTHING_AT_MOST_SECONDS * u64::from(SAMPLE_RATE)).div_ceil(A_RUN) - 1, false, true);
        assert_eq!(just_before.next_frame(rule()).level(), FULL);
    }

    #[test]
    fn after_thirty_seconds_fed_nothing_a_chain_still_heard_begins_to_fade_and_is_not_yet_let_go() {
        let first_faded = fed_nothing_for_thirty_seconds_and_still_heard().next_frame(rule());
        assert!(first_faded.level() < FULL);
        assert!(!first_faded.is_over(rule()));
    }

    #[test]
    fn once_faded_over_the_engines_fade_a_chain_is_silent_and_let_go() {
        let frames_of_the_fade = (FADE_SECONDS * SAMPLE_RATE as f32) as usize + 1;
        let faded = (0..frames_of_the_fade).fold(fed_nothing_for_thirty_seconds_and_still_heard(), |quieting, _| quieting.next_frame(rule()));
        assert_eq!(faded.level(), GONE);
        assert!(faded.is_over(rule()));
    }

    #[test]
    fn a_fade_once_begun_goes_on_even_if_the_chain_is_fed_again() {
        let begun = fed_nothing_for_thirty_seconds_and_still_heard().next_frame(rule());
        let fed_again = begun.after_a_run(A_RUN, true, true).next_frame(rule());
        assert!(fed_again.level() < begun.level());
    }

    struct StopsWithItsTrack;

    impl crate::effect::Effect for StopsWithItsTrack {
        fn process(&mut self, _: &mut [Stereo]) {}

        fn reset(&mut self) {}

        fn latency_frames(&self) -> u32 {
            0
        }

        fn rings_on_after_its_track_is_deleted(&self) -> bool {
            false
        }
    }

    const TRACK: u32 = 7;
    const SLOT_BEFORE: usize = 3;

    fn slot_before(track: u32) -> Option<usize> {
        (track == TRACK).then_some(SLOT_BEFORE)
    }

    #[test]
    fn a_track_chain_rings_out_from_its_slot_before_once_its_track_is_gone() {
        let chain = EffectChain::new(TRACK, Vec::new(), &[], SAMPLE_RATE);
        assert_eq!(rings_out_from(&chain, |_| None, slot_before), Some(SLOT_BEFORE));
        assert_eq!(rings_out_from(&chain, |_| Some(0), slot_before), None, "its track is still there");
        assert_eq!(rings_out_from(&chain, |_| None, |_| None), None, "its track was not there before either");
    }

    #[test]
    fn neither_a_bus_chain_nor_one_with_an_effect_that_stops_with_its_track_rings_out() {
        let on_a_bus = EffectChain::for_strip(crate::effect_chain::Strip::Bus(TRACK), Vec::new(), &[], SAMPLE_RATE);
        let stopping = EffectChain::new(TRACK, vec![Box::new(StopsWithItsTrack)], &[], SAMPLE_RATE);
        let placed = EffectChain::new(TRACK, vec![crate::knobs::Placed::boxed(0, "plugin", Box::new(StopsWithItsTrack))], &[], SAMPLE_RATE);
        assert_eq!(rings_out_from(&on_a_bus, |_| None, slot_before), None);
        assert_eq!(rings_out_from(&stopping, |_| None, slot_before), None);
        assert_eq!(rings_out_from(&placed, |_| None, slot_before), None, "a placed effect says what the effect in it says");
    }
}
