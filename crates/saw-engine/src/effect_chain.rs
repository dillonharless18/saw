use crate::cycle::Cycle;
use crate::effect::{Effect, HeardLater};
use crate::heading::Destination;
use crate::instrument::MOST_FRAMES_A_BLOCK;
use crate::kept_runs::KeptRuns;
use crate::knobs::{EffectsCurves, Knobs};
use crate::sources::Sources;
use crate::stereo::Stereo;
use crate::strips::StripLevels;
use crate::transport::Transport;
use crate::{FADE_SECONDS, faded_towards};

pub const MOST_FRAMES_A_RUN: usize = MOST_FRAMES_A_BLOCK;

pub struct WorkedAhead<'a> {
    pub track: u32,
    pub sources: &'a mut Sources,
    pub at: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strip {
    Track(u32),
    Bus(u32),
    Master,
}

const NO_LEAD: u64 = 0;
const ON: f32 = 1.0;
const OFF: f32 = 0.0;

struct Switched {
    effect: Box<dyn Effect>,
    as_late: HeardLater,
    on: bool,
    through_it: f32,
    told: Transport,
}

impl Switched {
    fn new(effect: Box<dyn Effect>, on: bool) -> Switched {
        let as_late = HeardLater::by(effect.latency_frames() as usize);
        Switched { effect, as_late, on, through_it: if on { ON } else { OFF }, told: Transport::STOPPED_AT_THE_START }
    }

    fn processes(&self) -> bool {
        self.on || self.through_it != OFF
    }

    fn will_work(&mut self, run: &[Stereo], now: Transport, curves: &EffectsCurves, strip: Strip) {
        if self.processes() {
            self.told = now;
            self.effect.told(now);
            let knobs = self.knobs(curves, strip);
            self.effect.will_process_following(run, knobs);
        }
    }

    fn knobs<'c>(&self, curves: &'c EffectsCurves, strip: Strip) -> Knobs<'c> {
        Knobs::following(curves.knobs_of(strip, self.effect.placed()), self.told)
    }

    fn work(&mut self, run: &mut [Stereo], dry: &mut [Stereo], fade_step: f32, curves: &EffectsCurves, strip: Strip) {
        dry.copy_from_slice(run);
        self.as_late.process(dry);
        let target = if self.on { ON } else { OFF };
        let settled = self.through_it == target;
        let knobs = self.knobs(curves, strip);
        match (settled, self.on) {
            (true, true) => self.effect.process_following(run, knobs),
            (true, false) => run.copy_from_slice(dry),
            (false, _) => {
                self.effect.process_following(run, knobs);
                for (worked, dry) in run.iter_mut().zip(dry.iter()) {
                    self.through_it = faded_towards(self.through_it, target, fade_step);
                    *worked = *worked * self.through_it + *dry * (ON - self.through_it);
                }
            }
        }
    }
}

pub struct EffectChain {
    strip: Strip,
    effects: Vec<Switched>,
    next_effect: usize,
    latency: u64,
    lead: u64,
    latency_after_it: u64,
    kept: KeptRuns,
    ahead: Option<Sources>,
    letting_go: bool,
    waits_to_leave: bool,
    fade_step: f32,
    run: [Stereo; MOST_FRAMES_A_RUN],
    dry: [Stereo; MOST_FRAMES_A_RUN],
    levels: [StripLevels; MOST_FRAMES_A_RUN],
    now: Transport,
}

impl EffectChain {
    pub fn new(track: u32, effects: Vec<Box<dyn Effect>>, on: &[bool], sample_rate: u32) -> Box<EffectChain> {
        Self::for_strip(Strip::Track(track), effects, on, sample_rate)
    }

    pub fn for_strip(strip: Strip, effects: Vec<Box<dyn Effect>>, on: &[bool], sample_rate: u32) -> Box<EffectChain> {
        let latency = latency_of(&effects);
        let ahead = matches!(strip, Strip::Track(_)).then(|| Sources::new(sample_rate));
        let effects = effects.into_iter().enumerate().map(|(place, effect)| Switched::new(effect, on.get(place).copied().unwrap_or(true))).collect();
        Box::new(EffectChain {
            strip,
            effects,
            next_effect: 0,
            latency,
            lead: NO_LEAD,
            latency_after_it: NO_LEAD,
            kept: KeptRuns::with_room(0),
            ahead,
            letting_go: false,
            waits_to_leave: false,
            fade_step: ON / (FADE_SECONDS * sample_rate as f32),
            run: [Stereo::SILENCE; MOST_FRAMES_A_RUN],
            dry: [Stereo::SILENCE; MOST_FRAMES_A_RUN],
            levels: [StripLevels::SILENT; MOST_FRAMES_A_RUN],
            now: Transport::STOPPED_AT_THE_START,
        })
    }

    pub fn with_room_to_line_up(mut self: Box<Self>, frames: usize) -> Box<EffectChain> {
        self.kept = KeptRuns::with_room(frames);
        self
    }

    #[cfg(test)]
    pub fn room_to_line_up(&self) -> usize {
        self.kept.room()
    }

    pub fn given_room_to_line_up(&mut self, mut room: KeptRuns) -> KeptRuns {
        room.carries_on_from(&self.kept);
        std::mem::replace(&mut self.kept, room)
    }

    pub fn switch(&mut self, place: usize, on: bool) {
        if let Some(switched) = self.effects.get_mut(place) {
            switched.on = on;
        }
    }

    pub fn strip(&self) -> Strip {
        self.strip
    }

    pub fn track(&self) -> Option<u32> {
        match self.strip {
            Strip::Track(track) => Some(track),
            Strip::Bus(_) | Strip::Master => None,
        }
    }

    pub fn bus(&self) -> Option<u32> {
        match self.strip {
            Strip::Bus(bus) => Some(bus),
            Strip::Track(_) | Strip::Master => None,
        }
    }

    pub fn latency(&self) -> u64 {
        self.latency
    }

    pub fn lead(&self) -> u64 {
        self.lead
    }

    pub fn told(&mut self, now: Transport) {
        self.now = now;
    }

    fn ahead_of_the_run(&self) -> u64 {
        match self.strip {
            Strip::Track(_) => self.lead,
            Strip::Bus(_) => self.latency,
            Strip::Master => NO_LEAD,
        }
    }

    fn told_to_the_effect_at(&self, place: usize) -> Transport {
        let before_it: u64 = self.effects[..place].iter().map(|switched| u64::from(switched.effect.latency_frames())).sum();
        let ahead = i128::from(self.ahead_of_the_run()) - i128::from(before_it);
        self.now.moved_by(i64::try_from(ahead).unwrap_or(if ahead > 0 { i64::MAX } else { i64::MIN }))
    }

    pub fn leads_also_by(&mut self, latency_after_it: u64) -> bool {
        let lead = self.latency + latency_after_it;
        let changed = lead != self.lead;
        if changed {
            self.lets_go_of_what_it_played();
        }
        self.lead = lead;
        self.latency_after_it = latency_after_it;
        changed
    }

    pub fn lets_go(&mut self) {
        self.lets_go_of_what_it_played();
        self.lead = NO_LEAD;
        self.latency_after_it = NO_LEAD;
    }

    fn lets_go_of_what_it_played(&mut self) {
        if let Some(sources) = self.ahead.as_mut() {
            sources.release_every_held_voice();
            self.letting_go = true;
        }
    }

    pub fn carries_on_from(&mut self, old: &mut EffectChain) {
        std::mem::swap(&mut self.ahead, &mut old.ahead);
        self.kept.carries_on_from(&old.kept);
        self.lead = old.lead;
        self.latency_after_it = old.latency_after_it;
        self.letting_go = old.letting_go;
    }

    pub fn sources_letting_go(&mut self) -> Option<&mut Sources> {
        if self.letting_go && !self.works_ahead() { self.ahead.as_mut() } else { None }
    }

    pub fn stops_letting_go_once_silent(&mut self) {
        self.letting_go &= !self.works_ahead() && self.ahead.as_ref().is_some_and(|sources| !sources.is_silent());
    }

    pub fn is_letting_go(&self) -> bool {
        self.letting_go
    }

    pub fn works_ahead_of(&self, track: u32) -> bool {
        self.strip == Strip::Track(track) && self.works_ahead()
    }

    fn works_ahead(&self) -> bool {
        self.leads() && self.ahead.is_some()
    }

    pub fn stands_in_while_it_leads(&self) -> bool {
        self.effects.is_empty() && self.leads()
    }

    pub fn waits_to_leave_until_it_leads_by_nothing(&mut self) {
        self.waits_to_leave = true;
    }

    pub fn has_waited_long_enough(&self) -> bool {
        self.waits_to_leave && !self.leads()
    }

    pub fn leads(&self) -> bool {
        self.lead > NO_LEAD
    }

    pub fn sources_heard(&mut self) -> Option<&mut Sources> {
        if self.works_ahead() || self.letting_go { self.ahead.as_mut() } else { None }
    }

    pub fn worked_ahead_of(&mut self, frame: u64, cycle: Cycle) -> Option<WorkedAhead<'_>> {
        let track = self.track()?;
        if !self.works_ahead() {
            return None;
        }
        let at = cycle.heard_ahead(frame, self.lead);
        self.ahead.as_mut().map(|sources| WorkedAhead { track, sources, at })
    }

    pub fn rings_on_after_its_track_is_deleted(&self) -> bool {
        self.effects.iter().all(|switched| switched.effect.rings_on_after_its_track_is_deleted())
    }

    pub fn sources_ringing_out_at(&mut self, frame: u64, cycle: Cycle) -> Option<(u64, &mut Sources)> {
        let at = if self.works_ahead() { cycle.heard_ahead(frame, self.lead) } else { frame };
        self.stops_letting_go_once_silent();
        self.sources_heard().map(|sources| (at, sources))
    }

    pub fn take(&mut self, at: usize, dry: Stereo, levels: StripLevels) {
        self.run[at] = dry;
        self.levels[at] = levels;
    }

    pub fn adds(&mut self, at: usize, dry: Stereo) {
        self.run[at] = self.run[at] + dry;
    }

    pub fn work(&mut self, frames: usize, curves: &EffectsCurves) {
        self.starts_work(frames, curves);
        while self.works_the_next_effect(frames, curves) {}
    }

    fn starts_work(&mut self, frames: usize, curves: &EffectsCurves) {
        self.next_effect = 0;
        self.tells_the_next_effect(frames, curves);
    }

    fn works_the_next_effect(&mut self, frames: usize, curves: &EffectsCurves) -> bool {
        let Some(switched) = self.effects.get_mut(self.next_effect) else { return false };
        switched.work(&mut self.run[..frames], &mut self.dry[..frames], self.fade_step, curves, self.strip);
        self.next_effect += 1;
        self.tells_the_next_effect(frames, curves);
        true
    }

    fn tells_the_next_effect(&mut self, frames: usize, curves: &EffectsCurves) {
        if self.next_effect >= self.effects.len() {
            return;
        }
        let now = self.told_to_the_effect_at(self.next_effect);
        self.effects[self.next_effect].will_work(&self.run[..frames], now, curves, self.strip);
    }

    pub fn heard(&self, at: usize) -> Stereo {
        self.levels[at].heard(self.run[at])
    }

    pub fn headed_in_line(&self, at: usize, latency_at: impl Fn(Destination) -> u64) -> [(Destination, Stereo); 2] {
        self.levels[at].headed_from(|to| self.worked_in_line_with(at, latency_at(to)))
    }

    pub fn heard_in_line_with(&self, at: usize, latency_there: u64) -> Stereo {
        self.levels[at].heard(self.worked_in_line_with(at, latency_there))
    }

    fn worked_in_line_with(&self, at: usize, latency_there: u64) -> Stereo {
        self.kept.later(&self.run, at, self.latency_after_it.saturating_sub(latency_there))
    }

    pub fn keeps_the_run(&mut self, frames: usize) {
        self.kept.keep(&self.run[..frames]);
    }
}

pub fn work_side_by_side(chains: &mut [Box<EffectChain>], which: impl Fn(&EffectChain) -> bool, frames: usize, curves: &EffectsCurves) {
    start_side_by_side(chains, |_, chain| which(chain), frames, curves);
    work_the_started_side_by_side(chains, |_, chain| which(chain), frames, curves);
}

pub fn start_side_by_side(chains: &mut [Box<EffectChain>], which: impl Fn(usize, &EffectChain) -> bool, frames: usize, curves: &EffectsCurves) {
    chains.iter_mut().enumerate().filter(|(place, chain)| which(*place, chain)).for_each(|(_, chain)| chain.starts_work(frames, curves));
}

pub fn work_the_started_side_by_side(chains: &mut [Box<EffectChain>], which: impl Fn(usize, &EffectChain) -> bool, frames: usize, curves: &EffectsCurves) {
    while works_each_chains_next_effect(chains, &which, frames, curves) {}
}

fn works_each_chains_next_effect(chains: &mut [Box<EffectChain>], which: &impl Fn(usize, &EffectChain) -> bool, frames: usize, curves: &EffectsCurves) -> bool {
    let mut any_worked = false;
    for (_, chain) in chains.iter_mut().enumerate().filter(|(place, chain)| which(*place, chain)) {
        any_worked |= chain.works_the_next_effect(frames, curves);
    }
    any_worked
}

fn latency_of(effects: &[Box<dyn Effect>]) -> u64 {
    effects.iter().map(|effect| u64::from(effect.latency_frames())).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::ScaledAndRaised;
    use crate::gains::Gains;
    use crate::heading::Heading;
    use crate::synth::NoteKey;

    const TRACK: u32 = 3;
    const SAMPLE_RATE: u32 = 48_000;
    const SIDES_APART: Stereo = Stereo { left: 0.5, right: -0.25 };
    const PANNED_LEFT: StripLevels = StripLevels { gains: Gains { left: 1.0, right: 0.5 }, heading: Heading::TO_THE_MASTER };

    fn halved_then_raised() -> Vec<Box<dyn Effect>> {
        vec![Box::new(ScaledAndRaised { scaled_by: 0.5, then_raised_by: 0.0 }), Box::new(ScaledAndRaised { scaled_by: 1.0, then_raised_by: 0.25 })]
    }

    #[test]
    fn a_frame_taken_is_heard_at_the_levels_taken_with_it_after_the_effects_work_on_the_run() {
        let mut chain = EffectChain::new(TRACK, halved_then_raised(), &[], SAMPLE_RATE);
        chain.take(0, SIDES_APART, PANNED_LEFT);
        chain.take(1, Stereo::SILENCE, StripLevels::SILENT);
        chain.work(2, &EffectsCurves::NONE);

        let worked = Stereo { left: 0.5, right: 0.125 };
        assert_eq!(chain.heard(0), PANNED_LEFT.heard(worked));
        assert_eq!(chain.heard(1), Stereo::SILENCE);
    }

    #[test]
    fn the_effects_work_only_the_frames_of_the_run() {
        let mut chain = EffectChain::new(TRACK, halved_then_raised(), &[], SAMPLE_RATE);
        chain.take(0, SIDES_APART, StripLevels::UNITY);
        chain.take(1, SIDES_APART, StripLevels::UNITY);
        chain.work(1, &EffectsCurves::NONE);

        assert_eq!(chain.heard(1), SIDES_APART);
        assert_eq!(chain.track(), Some(TRACK));
    }

    #[test]
    fn a_chains_latency_is_its_effects_together_and_only_a_latent_chain_works_its_track_ahead() {
        let latent: Vec<Box<dyn Effect>> = vec![Box::new(HeardLater::by(10)), Box::new(ScaledAndRaised { scaled_by: 1.0, then_raised_by: 0.0 }), Box::new(HeardLater::by(5))];
        let mut latent = EffectChain::new(TRACK, latent, &[], SAMPLE_RATE);
        let mut not_latent = EffectChain::new(TRACK, halved_then_raised(), &[], SAMPLE_RATE);
        assert!(!latent.works_ahead_of(TRACK), "a chain leads by nothing until it is told what comes after it");
        latent.leads_also_by(0);
        not_latent.leads_also_by(0);

        assert_eq!((latent.latency(), not_latent.latency()), (15, 0));
        assert!(latent.works_ahead_of(TRACK) && !latent.works_ahead_of(TRACK + 1));
        assert!(!not_latent.works_ahead_of(TRACK));
    }

    #[test]
    fn a_track_chain_leads_by_its_latency_and_the_latency_after_it_and_works_ahead_while_it_leads_at_all() {
        let mut chain = EffectChain::new(TRACK, vec![Box::new(HeardLater::by(10))], &[], SAMPLE_RATE);
        assert!(chain.leads_also_by(30));
        assert_eq!((chain.latency(), chain.lead()), (10, 40));
        assert!(!chain.leads_also_by(30));
        assert_eq!(chain.worked_ahead_of(1_000, Cycle::OFF).map(|ahead| ahead.at), Some(1_040));

        let mut empty = EffectChain::new(TRACK, Vec::new(), &[], SAMPLE_RATE);
        assert!(!empty.works_ahead_of(TRACK));
        empty.leads_also_by(25);
        assert!(empty.works_ahead_of(TRACK));
        assert_eq!(empty.worked_ahead_of(0, Cycle::OFF).map(|ahead| ahead.at), Some(25));
    }

    #[test]
    fn a_chain_put_in_place_of_another_carries_on_its_lead_so_an_unchanged_lead_is_no_change() {
        let mut old = EffectChain::new(TRACK, vec![Box::new(HeardLater::by(10))], &[], SAMPLE_RATE);
        old.leads_also_by(30);
        let mut new = EffectChain::new(TRACK, vec![Box::new(HeardLater::by(10))], &[], SAMPLE_RATE);

        new.carries_on_from(&mut old);

        assert_eq!(new.lead(), 40);
        assert!(!new.leads_also_by(30));
        assert!(new.leads_also_by(0));
    }

    #[test]
    fn a_chain_whose_lead_changes_lets_go_of_what_it_played_and_is_heard_until_it_is_silent() {
        let mut chain = EffectChain::new(TRACK, vec![Box::new(HeardLater::by(10))], &[], SAMPLE_RATE);
        chain.leads_also_by(0);
        let held = NoteKey { track: TRACK, pitch: 60, start_tick: 0 };
        let settings = saw_core::Sound::Synth.default_settings().unwrap();
        let sources = chain.sources_heard().unwrap();
        sources.synth.note_on(held, settings, 0, 100, u64::MAX, 0);
        (0..RUN).for_each(|frame| sources.next_samples(frame as u64, 1.0).for_each(drop));

        assert!(chain.leads_also_by(20));
        assert!(chain.is_letting_go() && chain.sources_letting_go().is_none(), "while it leads, what it lets go is heard worked ahead");
        chain.lets_go();

        let mut frames_until_silent = 0;
        while let Some(sources) = chain.sources_letting_go() {
            sources.next_samples(0, 1.0).for_each(drop);
            chain.stops_letting_go_once_silent();
            frames_until_silent += 1;
        }
        assert!(frames_until_silent > 1, "the released note dies away rather than stopping at once");
    }

    #[test]
    fn a_bus_chain_belongs_to_no_track_and_never_works_ahead() {
        let mut chain = EffectChain::for_strip(Strip::Bus(TRACK), vec![Box::new(HeardLater::by(10))], &[], SAMPLE_RATE);
        assert_eq!((chain.track(), chain.bus(), chain.latency()), (None, Some(TRACK), 10));
        assert!(!chain.works_ahead_of(TRACK));
        assert!(chain.worked_ahead_of(0, Cycle::OFF).is_none());
    }

    #[test]
    fn the_master_chain_belongs_to_no_track_or_bus_and_never_works_ahead() {
        let mut chain = EffectChain::for_strip(Strip::Master, vec![Box::new(HeardLater::by(10))], &[], SAMPLE_RATE);
        chain.leads_also_by(0);
        assert_eq!((chain.track(), chain.bus(), chain.latency()), (None, None, 10));
        assert!(!chain.works_ahead_of(TRACK));
        assert!(chain.worked_ahead_of(0, Cycle::OFF).is_none() && chain.sources_heard().is_none());
    }

    #[test]
    fn a_chain_hears_each_frame_where_its_strip_heads() {
        let mut chain = EffectChain::new(TRACK, Vec::new(), &[], SAMPLE_RATE);
        let to_a_bus = StripLevels { heading: Heading::settled_at(Destination::Bus(2)), ..PANNED_LEFT };
        chain.take(0, SIDES_APART, to_a_bus);
        chain.work(1, &EffectsCurves::NONE);
        assert_eq!(chain.headed_in_line(0, |_| 0), to_a_bus.headed(SIDES_APART));
    }

    fn worked_ahead_for_a_later_bus(room: usize) -> Box<EffectChain> {
        let mut chain = EffectChain::new(TRACK, Vec::new(), &[], SAMPLE_RATE).with_room_to_line_up(room);
        chain.leads_also_by(3);
        chain
    }

    fn a_run_counting_up(chain: &mut EffectChain, from: f32, frames: usize) {
        for at in 0..frames {
            chain.take(at, Stereo::centred(from + at as f32), StripLevels::UNITY);
        }
        chain.work(frames, &EffectsCurves::NONE);
    }

    #[test]
    fn worked_ahead_for_a_later_bus_a_chain_holds_back_what_heads_or_is_sent_elsewhere_by_the_difference() {
        let mut chain = worked_ahead_for_a_later_bus(3);
        a_run_counting_up(&mut chain, 1.0, 4);
        chain.keeps_the_run(4);
        a_run_counting_up(&mut chain, 5.0, 2);

        assert_eq!(chain.heard_in_line_with(1, 3), Stereo::centred(6.0));
        assert_eq!(chain.heard_in_line_with(1, 1), Stereo::centred(4.0));
        assert_eq!(chain.heard_in_line_with(1, 0), Stereo::centred(3.0));
        assert_eq!(chain.headed_in_line(1, |_| 0)[0].1, Stereo::centred(3.0));
    }

    #[test]
    fn given_more_room_a_chain_carries_on_from_what_it_kept_and_hands_back_the_old_room() {
        let mut chain = worked_ahead_for_a_later_bus(1);
        a_run_counting_up(&mut chain, 1.0, 4);
        chain.keeps_the_run(4);
        let old = chain.given_room_to_line_up(KeptRuns::with_room(3));
        a_run_counting_up(&mut chain, 5.0, 1);

        assert_eq!(old.room(), 1);
        assert_eq!(chain.heard_in_line_with(0, 2), Stereo::centred(4.0));
        assert_eq!(chain.heard_in_line_with(0, 1), Stereo::SILENCE);
    }

    #[test]
    fn a_latent_chain_works_ahead_by_its_latency_but_never_past_a_cycles_last_frame() {
        let latent: Vec<Box<dyn Effect>> = vec![Box::new(HeardLater::by(100))];
        let mut chain = EffectChain::new(TRACK, latent, &[], SAMPLE_RATE);
        chain.leads_also_by(0);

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
        chain.work(RUN, &EffectsCurves::NONE);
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

    type Heard = std::sync::Arc<std::sync::Mutex<Vec<(&'static str, &'static str)>>>;

    struct Recorded {
        name: &'static str,
        heard: Heard,
        scaled_by: f32,
    }

    impl Effect for Recorded {
        fn will_process(&mut self, _audio: &[Stereo]) {
            self.heard.lock().unwrap().push((self.name, "told"));
        }

        fn process(&mut self, audio: &mut [Stereo]) {
            self.heard.lock().unwrap().push((self.name, "worked"));
            audio.iter_mut().for_each(|frame| *frame = *frame * self.scaled_by);
        }

        fn reset(&mut self) {}

        fn latency_frames(&self) -> u32 {
            0
        }
    }

    fn recorded(names: [&'static str; 2], heard: &Heard, on: &[bool]) -> Box<EffectChain> {
        let effects: Vec<Box<dyn Effect>> =
            names.iter().zip([0.5, 0.25]).map(|(&name, scaled_by)| Box::new(Recorded { name, heard: heard.clone(), scaled_by }) as Box<dyn Effect>).collect();
        EffectChain::new(TRACK, effects, on, SAMPLE_RATE)
    }

    fn taken(chains: &mut [Box<EffectChain>], sample: f32) {
        for chain in chains.iter_mut() {
            (0..RUN).for_each(|at| chain.take(at, Stereo::centred(sample), StripLevels::UNITY));
        }
    }

    #[test]
    fn chains_worked_side_by_side_tell_every_first_effect_its_run_before_any_is_worked_and_each_next_as_the_one_before_is_in() {
        let heard = Heard::default();
        let mut chains = vec![recorded(["a1", "a2"], &heard, &[]), recorded(["b1", "b2"], &heard, &[])];
        taken(&mut chains, 1.0);

        work_side_by_side(&mut chains, |_| true, RUN, &EffectsCurves::NONE);

        let told_and_worked = [("a1", "told"), ("b1", "told"), ("a1", "worked"), ("a2", "told"), ("b1", "worked"), ("b2", "told"), ("a2", "worked"), ("b2", "worked")];
        assert_eq!(*heard.lock().unwrap(), told_and_worked);
        assert!(chains.iter().all(|chain| (0..RUN).all(|at| chain.heard(at) == Stereo::centred(0.125))));
    }

    #[test]
    fn a_chain_worked_alone_tells_each_effect_its_run_just_before_working_it() {
        let heard = Heard::default();
        let mut chains = vec![recorded(["a1", "a2"], &heard, &[])];

        work_side_by_side(&mut chains, |_| true, RUN, &EffectsCurves::NONE);

        assert_eq!(*heard.lock().unwrap(), [("a1", "told"), ("a1", "worked"), ("a2", "told"), ("a2", "worked")]);
    }

    #[test]
    fn an_effect_fading_out_is_told_and_worked_until_it_has_faded() {
        let heard = Heard::default();
        let mut chains = vec![recorded(["a1", "a2"], &heard, &[])];
        chains[0].switch(0, false);

        work_side_by_side(&mut chains, |_| true, RUN, &EffectsCurves::NONE);
        let fading = heard.lock().unwrap().drain(..).collect::<Vec<_>>();
        (0..FADE_FRAMES / RUN + 1).for_each(|_| work_side_by_side(&mut chains, |_| true, RUN, &EffectsCurves::NONE));
        heard.lock().unwrap().clear();
        work_side_by_side(&mut chains, |_| true, RUN, &EffectsCurves::NONE);

        assert_eq!(fading, [("a1", "told"), ("a1", "worked"), ("a2", "told"), ("a2", "worked")]);
        assert_eq!(*heard.lock().unwrap(), [("a2", "told"), ("a2", "worked")]);
    }

    #[test]
    fn an_effect_switched_off_and_settled_is_neither_told_nor_worked() {
        let heard = Heard::default();
        let mut chains = vec![recorded(["a1", "a2"], &heard, &[false, true])];
        taken(&mut chains, 1.0);

        work_side_by_side(&mut chains, |_| true, RUN, &EffectsCurves::NONE);

        assert_eq!(*heard.lock().unwrap(), [("a2", "told"), ("a2", "worked")]);
        assert_eq!(chains[0].heard(0), Stereo::centred(0.25));
    }

    #[test]
    fn switching_an_effect_in_no_such_place_changes_nothing() {
        let mut chain = EffectChain::new(TRACK, halved_then_raised(), &[], SAMPLE_RATE);

        chain.switch(2, false);

        assert!(a_run_of(&mut chain, 1.0).iter().all(|&heard| heard == 0.75));
    }

    type KnobsSeen = std::sync::Arc<std::sync::Mutex<Vec<(&'static str, Vec<(u32, f32)>)>>>;

    const SEES_ITS_KNOBS: &str = "test:sees-its-knobs";
    const LATE: &str = "test:heard-later";

    struct SeesItsKnobs(KnobsSeen);

    impl Effect for SeesItsKnobs {
        fn will_process_following(&mut self, _audio: &[Stereo], knobs: Knobs<'_>) {
            self.0.lock().unwrap().push(("before it is asked", knobs.each_at(0).collect()));
        }

        fn process(&mut self, _audio: &mut [Stereo]) {}

        fn process_following(&mut self, _audio: &mut [Stereo], knobs: Knobs<'_>) {
            self.0.lock().unwrap().push(("as it works", knobs.each_at(0).collect()));
        }

        fn reset(&mut self) {}

        fn latency_frames(&self) -> u32 {
            0
        }
    }

    #[test]
    fn an_effect_is_handed_before_it_is_asked_the_same_knobs_it_works_with_told_ahead_by_the_latency_after_it() {
        use saw_core::{Automated, Command, ControlId, CurveEdit, PluginRef, Project, StripKey, TimeSignature};

        let mut project = Project::empty_with_track_named("Bass", TimeSignature::new(4, 4));
        let track = project.tracks()[0].id;
        let strip = StripKey::Track(track);
        for id in [SEES_ITS_KNOBS, LATE] {
            project.apply(Command::AddEffect { strip, effect: PluginRef { id: id.to_string(), state: Vec::new() } }).unwrap();
        }
        let of = Automated::Control { strip, effect: project.strip(strip).unwrap().effect_slots[0].id, control: ControlId(1) };
        for (tick, value) in [(0, 0.0), (1_000, 1.0)] {
            project.apply(Command::EditCurve { of, edit: CurveEdit::Add { tick, value } }).unwrap();
        }
        let curves = EffectsCurves::of(&project, |tick| tick);
        let seen = KnobsSeen::default();
        let effects: Vec<Box<dyn Effect>> =
            vec![crate::knobs::Placed::boxed(0, SEES_ITS_KNOBS, Box::new(SeesItsKnobs(seen.clone()))), crate::knobs::Placed::boxed(1, LATE, Box::new(HeardLater::by(100)))];
        let mut chain = EffectChain::new(track.0, effects, &[], SAMPLE_RATE);
        chain.leads_also_by(0);
        chain.told(Transport { playing: true, frame: 400, tempo_bpm: 120.0, meter: TimeSignature::new(4, 4), looped: None });

        chain.work(RUN, &curves);

        assert_eq!(*seen.lock().unwrap(), [("before it is asked", vec![(1, 0.5)]), ("as it works", vec![(1, 0.5)])]);
    }
}
