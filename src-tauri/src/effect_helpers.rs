use std::io;
use std::time::{Duration, Instant};

use saw_core::{Command, EffectSlotId, PluginRef, Project, StripKey};
use saw_engine::{Effect, Placed};
use saw_plugin_host::{Found, Parameter, Setting};

use crate::built_in_effects::saw_draws_its_window;
use crate::effect_start::{RunningEffect, StartsEffects};
use crate::for_the_engine::PlaysPlugins;
use crate::helper_starts::Wanted;
use crate::kept_effect::{KeptEffect, ToSet};
use crate::kept_helper::{Answered, Lent, StateToGive, ToRestate, sorted};
use crate::kept_helpers::{KeptHelpers, KeptPlugin};
use crate::plugin_helper::Starting;
use crate::what_helpers_share::{HelperAt, HelperChanges, SetOrLent, controls_changed, setting_the_effect};

type Chain<'a> = (StripKey, &'a [PluginRef]);

fn same_effects(one: &[PluginRef], other: &[PluginRef]) -> bool {
    one.len() == other.len() && one.iter().zip(other).all(|(one, other)| one.id == other.id)
}

fn chain_on<'a>(chains: &[Chain<'a>], strip: StripKey) -> Option<&'a [PluginRef]> {
    chains.iter().find(|(there, _)| *there == strip).map(|(_, effects)| *effects)
}

pub fn chain_changes(kept: &[Chain<'_>], wanted: &[Chain<'_>]) -> HelperChanges<StripKey> {
    HelperChanges {
        stop: kept.iter().filter(|(strip, _)| chain_on(wanted, *strip).is_none()).map(|(strip, _)| *strip).collect(),
        start: wanted.iter().filter(|(strip, effects)| !chain_on(kept, *strip).is_some_and(|kept| same_effects(kept, effects))).map(|(strip, _)| *strip).collect(),
        restate: kept
            .iter()
            .filter(|(strip, effects)| chain_on(wanted, *strip).is_some_and(|wanted| same_effects(effects, wanted) && *effects != wanted))
            .map(|(strip, _)| *strip)
            .collect(),
    }
}

pub fn effects_wanted(project: &Project) -> Vec<Chain<'_>> {
    project
        .strip_keys()
        .map(|strip| (strip, effects_of(project, strip)))
        .filter(|(_, effects)| !effects.is_empty())
        .collect()
}

fn chains_wanted(project: &Project, strips: impl IntoIterator<Item = StripKey>) -> Vec<Wanted> {
    strips.into_iter().map(|strip| Wanted::Effects(strip, effects_of(project, strip).to_vec())).collect()
}

pub fn effects_of(project: &Project, strip: StripKey) -> &[PluginRef] {
    project.strip(strip).map_or(&[], |strip| strip.effects.as_slice())
}

pub fn switches_of(project: &Project, strip: StripKey) -> &[bool] {
    project.strip(strip).map_or(&[], |strip| strip.effects_on.as_slice())
}

pub fn slots_of(project: &Project, strip: StripKey) -> Vec<EffectSlotId> {
    project.strip(strip).map_or_else(Vec::new, |strip| strip.effect_slots.iter().map(|slot| slot.id).collect())
}

pub fn effects_heard(project: &Project, strip: StripKey) -> impl Iterator<Item = (usize, &PluginRef)> {
    project.strip(strip).into_iter().flat_map(|strip| strip.effects_switched().enumerate()).filter_map(|(place, (effect, on))| on.then_some((place, effect)))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Switch {
    on: bool,
    in_the_engine: Option<usize>,
}

fn switches_kept(running: impl IntoIterator<Item = bool>, on: &[bool]) -> Vec<Switch> {
    let mut in_the_engine = 0;
    running
        .into_iter()
        .enumerate()
        .map(|(place, runs)| {
            let switch = Switch { on: on.get(place).copied().unwrap_or(true), in_the_engine: runs.then_some(in_the_engine) };
            in_the_engine += usize::from(runs);
            switch
        })
        .collect()
}

fn switched(kept: &[Switch], wanted: &[bool]) -> Vec<(usize, Switch)> {
    kept.iter().zip(wanted).enumerate().filter(|(_, (kept, wanted))| kept.on != **wanted).map(|(place, (kept, &on))| (place, Switch { on, ..*kept })).collect()
}

pub fn places_starting(wanted: &[PluginRef], running: &[Option<String>]) -> Vec<usize> {
    wanted.iter().enumerate().filter(|(place, plugin)| running.get(*place).and_then(Option::as_deref) != Some(plugin.id.as_str())).map(|(place, _)| place).collect()
}

pub fn places_kept(slots_then: &[EffectSlotId], slots_now: &[EffectSlotId]) -> Vec<(usize, usize)> {
    slots_then.iter().enumerate().filter_map(|(then, slot)| Some((then, slots_now.iter().position(|now| now == slot)?))).collect()
}

pub type EffectPlaceAndSlot = (StripKey, usize, Option<EffectSlotId>);

pub type EffectBegun = (PluginRef, io::Result<RunningEffect>);

pub fn chain_started(start: &impl StartsEffects, effects: &[PluginRef], starting: Starting) -> Vec<EffectBegun> {
    effects.iter().map(|plugin| (plugin.clone(), start.effect_started(plugin, starting))).collect()
}

struct KeptChain {
    strip: StripKey,
    switches: Vec<Switch>,
    slots: Vec<EffectSlotId>,
}

impl KeptChain {
    fn follow_the_switches(&mut self, project: &Project, engine: &mut impl PlaysPlugins) {
        for (place, switch) in switched(&self.switches, switches_of(project, self.strip)) {
            if let Some(in_the_engine) = switch.in_the_engine {
                engine.switch_effect(self.strip, in_the_engine, switch.on);
            }
            self.switches[place] = switch;
        }
    }

    fn follow(&mut self, project: &Project, engine: &mut impl PlaysPlugins) {
        self.follow_the_switches(project, engine);
        self.slots = slots_of(project, self.strip);
    }
}

fn no_effect_window(strip: StripKey, place: usize) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, format!("{strip} has no running effect in place {} to show", place + 1))
}

fn drawn_by_saw() -> io::Error {
    io::Error::new(io::ErrorKind::Unsupported, "SAW draws its window itself")
}

fn no_effect_in(strip: StripKey, place: usize) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, format!("{strip} has no effect in place {}", place + 1))
}

pub const A_HELPER_RINGS_OUT_AT_MOST: Duration = Duration::from_secs(60);

pub fn keeps_ringing_out(held_by_the_engine: bool, stopped: bool, ringing_for: Duration) -> bool {
    held_by_the_engine && !stopped && ringing_for < A_HELPER_RINGS_OUT_AT_MOST
}

struct RingingOut {
    effect: KeptEffect,
    since: Instant,
}

impl RingingOut {
    fn keeps_ringing_at(&mut self, now: Instant) -> bool {
        keeps_ringing_out(self.effect.is_held_by_the_engine(), self.effect.has_stopped(), now.saturating_duration_since(self.since))
    }
}

pub fn effect_lent_to_open_its_window(helpers: &mut KeptHelpers, strip: StripKey, place: usize) -> io::Result<Lent> {
    if helpers.effect(strip, place).is_some_and(|kept| saw_draws_its_window(&kept.plugin().id)) {
        return Err(drawn_by_saw());
    }
    let Some(kept) = helpers.effect(strip, place) else { return Err(no_effect_window(strip, place)) };
    if kept.is_down() {
        return Err(no_effect_window(strip, place));
    }
    kept.lent_to_open_its_window().map_err(|_| no_effect_window(strip, place))
}

pub fn effect_controls_of(helpers: &mut KeptHelpers, strip: StripKey, place: usize) -> io::Result<Vec<Parameter>> {
    helpers.effect(strip, place).ok_or_else(|| no_effect_in(strip, place))?.controls()
}

pub fn effect_lent_to_set(helpers: &mut KeptHelpers, strip: StripKey, place: usize, settings: &[Setting]) -> io::Result<SetOrLent> {
    match helpers.effect(strip, place).ok_or_else(|| no_effect_in(strip, place))?.lent_to_set(settings)? {
        ToSet::Set(changed) => Ok(SetOrLent::Set(Box::new(controls_changed(changed, |effect| setting_the_effect(strip, place, effect))))),
        ToSet::Lent(lent) => Ok(SetOrLent::Lent(lent)),
    }
}

fn running_ids(helpers: &mut KeptHelpers, strip: StripKey) -> Vec<Option<String>> {
    helpers.on_mut(strip).map(|kept| (!kept.is_down()).then(|| kept.plugin().id.clone())).collect()
}

#[derive(Default)]
pub struct EffectHelpers {
    chains: Vec<KeptChain>,
    ringing_out: Vec<RingingOut>,
}

impl EffectHelpers {
    fn chain_on(&self, strip: StripKey) -> Option<&KeptChain> {
        self.chains.iter().find(|chain| chain.strip == strip)
    }

    fn edits_left_on(&self, helpers: &mut KeptHelpers, strip: StripKey, slots_now: &[EffectSlotId], ids_now: &[String]) -> Vec<Command> {
        let Some(chain) = self.chain_on(strip) else { return Vec::new() };
        let mut edits = Vec::new();
        for (then, now) in places_kept(&chain.slots, slots_now) {
            let Some(id) = ids_now.get(now) else { continue };
            edits.extend(helpers.edits_left_by(HelperAt::Effect(strip, then), id).into_iter().map(|effect| setting_the_effect(strip, now, effect)));
        }
        edits
    }

    pub fn kept_chain(&mut self, helpers: &mut KeptHelpers, strip: StripKey, begun: Vec<EffectBegun>, on: &[bool], slots: Vec<EffectSlotId>, engine: &mut impl PlaysPlugins) -> Vec<Command> {
        let ids_now: Vec<String> = begun.iter().map(|(plugin, _)| plugin.id.clone()).collect();
        let edits = self.edits_left_on(helpers, strip, &slots, &ids_now);
        let switches = switches_kept(begun.iter().map(|(_, started)| started.is_ok()), on);
        let mut chain: Vec<Box<dyn Effect>> = Vec::new();
        let mut kept = Vec::new();
        for (place, (plugin, started)) in begun.into_iter().enumerate() {
            let held = started.map(|RunningEffect { effect, held_by }| {
                let reported = effect.latency_frames();
                chain.push(Placed::boxed(place, &plugin.id, effect));
                (held_by, reported)
            });
            kept.push(KeptEffect::of(plugin, held));
        }
        let on_in_the_engine = switches.iter().filter(|switch| switch.in_the_engine.is_some()).map(|switch| switch.on).collect();
        engine.put_switched_effects_on(strip, chain, on_in_the_engine);
        self.rings_out(helpers, strip);
        if !kept.is_empty() {
            for (place, effect) in kept.into_iter().enumerate() {
                helpers.keep(HelperAt::Effect(strip, place), KeptPlugin::Effect(effect));
            }
            self.chains.push(KeptChain { strip, switches, slots });
        }
        edits
    }

    pub fn planned(&mut self, helpers: &mut KeptHelpers, project: &Project, engine: &mut impl PlaysPlugins) -> (Vec<Wanted>, Vec<StateToGive>) {
        let kept: Vec<(StripKey, Vec<PluginRef>)> = self.chains.iter().map(|chain| (chain.strip, helpers.on(chain.strip).map(|kept| kept.heading_for().clone()).collect())).collect();
        let kept: Vec<Chain<'_>> = kept.iter().map(|(strip, effects)| (*strip, effects.as_slice())).collect();
        let changes = chain_changes(&kept, &effects_wanted(project));
        for strip in changes.stop.iter().copied() {
            self.stop(helpers, strip, engine);
        }
        for chain in self.chains.iter_mut().filter(|chain| !changes.start.contains(&chain.strip)) {
            chain.follow(project, engine);
        }
        let reported_changed: Vec<StripKey> = self.chains.iter().filter(|chain| helpers.reported_changed_on(chain.strip) && !changes.start.contains(&chain.strip)).map(|chain| chain.strip).collect();
        let mut restates = Vec::new();
        let mut refused = Vec::new();
        let restate = changes.restating_too(self.chains.iter().filter(|chain| helpers.on(chain.strip).any(KeptPlugin::state_in_doubt)).map(|chain| chain.strip));
        for strip in restate.into_iter().filter(|strip| !reported_changed.contains(strip)) {
            match self.lent_to_restate(helpers, project, strip) {
                Some(lent) => restates.extend(lent),
                None => refused.push(strip),
            }
        }
        (chains_wanted(project, changes.start.into_iter().chain(refused).chain(reported_changed)), restates)
    }

    fn stop(&mut self, helpers: &mut KeptHelpers, strip: StripKey, engine: &mut impl PlaysPlugins) {
        engine.put_switched_effects_on(strip, Vec::new(), Vec::new());
        self.rings_out(helpers, strip);
    }

    fn rings_out(&mut self, helpers: &mut KeptHelpers, strip: StripKey) {
        let Some(place) = self.chains.iter().position(|chain| chain.strip == strip) else { return };
        self.chains.remove(place);
        let since = Instant::now();
        let effects = helpers.taken_off_the_strip(strip).into_iter().filter_map(|kept| match kept {
            KeptPlugin::Effect(effect) => Some(effect),
            KeptPlugin::Instrument(_) => None,
        });
        for mut effect in effects.filter(KeptEffect::is_held_by_the_engine) {
            effect.window_closed();
            self.ringing_out.push(RingingOut { effect, since });
        }
    }

    pub fn let_go_of_those_rung_out(&mut self, now: Instant) {
        self.ringing_out.retain_mut(|ringing| ringing.keeps_ringing_at(now));
        for ringing in &mut self.ringing_out {
            ringing.effect.window_closed();
        }
    }

    pub fn stop_those_ringing_out(&mut self) {
        self.ringing_out.clear();
    }

    pub fn given_back_ringing_out(&mut self, lent: Lent, answered: Answered) {
        let Some(ringing) = self.ringing_out.iter_mut().find(|ringing| ringing.effect.lent_as(&lent)) else { return };
        let _an_answer_after_its_track_is_gone_changes_nothing = ringing.effect.back(lent, answered);
        ringing.effect.window_closed();
    }

    pub fn stop_the_chains_lent_out(&mut self, helpers: &mut KeptHelpers, engine: &mut impl PlaysPlugins) {
        let lent: Vec<StripKey> = self.chains.iter().filter(|chain| helpers.on(chain.strip).any(KeptPlugin::is_lent)).map(|chain| chain.strip).collect();
        for strip in lent {
            self.stop(helpers, strip, engine);
        }
    }

    fn lent_to_restate(&mut self, helpers: &mut KeptHelpers, project: &Project, strip: StripKey) -> Option<Vec<StateToGive>> {
        self.chain_on(strip)?;
        let asked: Vec<(usize, ToRestate)> = helpers.on_mut(strip).zip(effects_of(project, strip)).enumerate().map(|(place, (kept, wanted))| (place, kept.lent_to_restate(wanted))).collect();
        let (to_give, refused) = sorted(asked);
        if refused.is_empty() {
            return Some(to_give);
        }
        for give in to_give {
            let _put_back_as_the_chain_starts_again = helpers.given_back(give.lent, Answered::Nothing);
        }
        None
    }

    pub fn already_running(&self, helpers: &mut KeptHelpers, strip: StripKey, effects: &[PluginRef]) -> bool {
        self.chain_on(strip).is_some()
            && !helpers.reported_changed_on(strip)
            && helpers.on(strip).map(KeptPlugin::plugin).eq(effects)
            && !helpers.on_mut(strip).any(KeptPlugin::wants_a_restart)
    }

    pub fn want_a_restart(&self, helpers: &mut KeptHelpers, strip: StripKey) -> bool {
        self.chain_on(strip).is_some() && helpers.on_mut(strip).any(KeptPlugin::wants_a_restart)
    }

    pub fn slot_running_at(&self, strip: StripKey, place: usize) -> Option<EffectSlotId> {
        self.chain_on(strip)?.slots.get(place).copied()
    }

    pub fn forget_the_slots(&mut self) {
        for chain in &mut self.chains {
            chain.slots.clear();
        }
    }

    pub fn place_and_slot(&self, at: HelperAt) -> Option<EffectPlaceAndSlot> {
        match at {
            HelperAt::Effect(strip, place) => Some((strip, place, self.slot_running_at(strip, place))),
            HelperAt::Instrument(_) => None,
        }
    }

    pub fn starting<'a>(&self, helpers: &mut KeptHelpers, chains: impl IntoIterator<Item = (StripKey, &'a [PluginRef])>) -> Vec<(StripKey, usize)> {
        chains
            .into_iter()
            .flat_map(|(strip, wanted)| {
                let running = if self.chain_on(strip).is_some() { running_ids(helpers, strip) } else { Vec::new() };
                places_starting(wanted, &running).into_iter().map(move |place| (strip, place))
            })
            .collect()
    }

    pub fn found(&self, helpers: &KeptHelpers, project: &Project, found: &[Found]) -> Vec<Wanted> {
        let is_found = |plugin: &PluginRef| found.iter().any(|found| found.id == plugin.id);
        let now_found = self.chains.iter().filter(|chain| helpers.on(chain.strip).any(|kept| kept.is_not_started() && is_found(kept.plugin()))).map(|chain| chain.strip);
        chains_wanted(project, now_found)
    }
}

#[cfg(test)]
mod tests {
    use saw_core::{BusId, PluginRef, Project, Sound, StripKey, TimeSignature, TrackId};

    use saw_core::{Command, Session};

    use std::time::Duration;

    use super::{
        A_HELPER_RINGS_OUT_AT_MOST, Switch, chain_changes, keeps_ringing_out, places_kept, places_starting, effects_wanted, switched, switches_kept,
    };
    use crate::what_helpers_share::HelperChanges;

    const TRACK_1: StripKey = StripKey::Track(TrackId(1));

    #[test]
    fn an_effect_restarted_is_found_by_its_slot_at_its_place_now_and_one_taken_off_is_found_nowhere() {
        let slots = |ids: &[u32]| ids.iter().copied().map(saw_core::EffectSlotId).collect::<Vec<_>>();
        assert_eq!(places_kept(&slots(&[4, 5, 6]), &slots(&[4, 5, 6])), vec![(0, 0), (1, 1), (2, 2)]);
        assert_eq!(places_kept(&slots(&[4, 5, 6]), &slots(&[6, 4])), vec![(0, 1), (2, 0)], "the effect in slot 5 was taken off; 6 moved to the front");
        assert_eq!(places_kept(&[], &slots(&[4])), Vec::new(), "a chain whose slots were let go at a swap names none");
    }
    const TRACK_2: StripKey = StripKey::Track(TrackId(2));

    fn quieter(state: u8) -> PluginRef {
        PluginRef { id: "fake:quieter".to_string(), state: vec![state] }
    }

    fn lowpass() -> PluginRef {
        PluginRef { id: "au:aufx:lpas:appl".to_string(), state: Vec::new() }
    }

    #[test]
    fn the_masters_effects_are_wanted_after_the_tracks_and_not_while_it_has_none() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let track = project.add_track_playing("Strings", Sound::Synth);
        let mut session = Session::new(project);
        assert!(effects_wanted(session.project()).is_empty());

        session.edit(vec![Command::AddEffect { strip: StripKey::Track(track), effect: quieter(1) }, Command::AddEffect { strip: StripKey::Master, effect: lowpass() }]).expect("the effects are added");

        let wanted: Vec<StripKey> = effects_wanted(session.project()).into_iter().map(|(strip, _)| strip).collect();
        assert_eq!(wanted, vec![StripKey::Track(track), StripKey::Master]);
    }

    #[test]
    fn every_bus_with_effects_is_wanted_between_the_tracks_and_the_master() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let track = project.add_track_playing("Strings", Sound::Synth);
        let mut session = Session::new(project);
        session.edit(vec![Command::AddBus { name: "Drums".to_string() }, Command::AddBus { name: "Dry".to_string() }]).expect("the buses are made");
        let drums = session.project().buses()[0].id;

        session
            .edit(vec![
                Command::AddEffect { strip: StripKey::Master, effect: lowpass() },
                Command::AddEffect { strip: StripKey::Bus(drums), effect: quieter(2) },
                Command::AddEffect { strip: StripKey::Track(track), effect: quieter(1) },
            ])
            .expect("the effects are added");

        let wanted: Vec<StripKey> = effects_wanted(session.project()).into_iter().map(|(strip, _)| strip).collect();
        assert_eq!(wanted, vec![StripKey::Track(track), StripKey::Bus(drums), StripKey::Master]);
    }

    #[test]
    fn a_helper_rings_out_while_the_engine_holds_its_effect_its_helper_runs_and_for_a_minute_at_most() {
        let a_while = Duration::from_secs(5);
        assert!(keeps_ringing_out(true, false, a_while));
        assert!(!keeps_ringing_out(false, false, a_while), "the engine has let go of it");
        assert!(!keeps_ringing_out(true, true, a_while), "its helper has stopped");
        assert!(!keeps_ringing_out(true, false, A_HELPER_RINGS_OUT_AT_MOST), "it has rung out for as long as any tail may");
    }

    #[test]
    fn a_chain_kept_and_wanted_alike_changes_nothing() {
        let chain = [quieter(1), lowpass()];
        assert_eq!(chain_changes(&[(TRACK_1, &chain)], &[(TRACK_1, &chain)]), HelperChanges::default());
    }

    #[test]
    fn a_chain_newly_wanted_is_started_and_one_no_longer_wanted_is_taken_off() {
        let chain = [quieter(1)];
        assert_eq!(
            chain_changes(&[(TRACK_1, &chain)], &[(TRACK_2, &chain)]),
            HelperChanges { stop: vec![TRACK_1], start: vec![TRACK_2], restate: Vec::new() }
        );
    }

    #[test]
    fn a_track_and_a_bus_of_the_same_number_keep_their_own_chains() {
        let (on_the_track, on_the_bus) = ([quieter(1)], [lowpass()]);
        let bus_1 = StripKey::Bus(BusId(1));

        assert_eq!(chain_changes(&[(TRACK_1, &on_the_track), (bus_1, &on_the_bus)], &[(TRACK_1, &on_the_track), (bus_1, &on_the_bus)]), HelperChanges::default());
        assert_eq!(
            chain_changes(&[(TRACK_1, &on_the_track)], &[(TRACK_1, &on_the_track), (bus_1, &on_the_bus)]),
            HelperChanges { stop: Vec::new(), start: vec![bus_1], restate: Vec::new() }
        );
    }

    #[test]
    fn a_chain_with_an_effect_added_removed_or_moved_is_started_again_whole() {
        let (one, two, moved) = ([quieter(1)], [quieter(1), lowpass()], [lowpass(), quieter(1)]);
        let started_again = HelperChanges { stop: Vec::new(), start: vec![TRACK_1], restate: Vec::new() };
        assert_eq!(chain_changes(&[(TRACK_1, &one)], &[(TRACK_1, &two)]), started_again);
        assert_eq!(chain_changes(&[(TRACK_1, &two)], &[(TRACK_1, &one)]), started_again);
        assert_eq!(chain_changes(&[(TRACK_1, &two)], &[(TRACK_1, &moved)]), started_again);
    }

    #[test]
    fn a_chain_whose_effects_keep_but_whose_states_change_is_given_the_states() {
        let (kept, wanted) = ([lowpass(), quieter(1)], [lowpass(), quieter(2)]);
        assert_eq!(
            chain_changes(&[(TRACK_1, &kept)], &[(TRACK_1, &wanted)]),
            HelperChanges { stop: Vec::new(), start: Vec::new(), restate: vec![TRACK_1] }
        );
    }

    #[test]
    fn an_effect_that_did_not_start_has_no_place_in_the_engine_and_those_after_it_move_up() {
        let kept = switches_kept([true, false, true], &[false, true, true]);

        assert_eq!(
            kept,
            vec![
                Switch { on: false, in_the_engine: Some(0) },
                Switch { on: true, in_the_engine: None },
                Switch { on: true, in_the_engine: Some(1) }
            ]
        );
    }

    #[test]
    fn a_chain_started_with_no_switches_given_has_every_effect_on() {
        assert!(switches_kept([true, true], &[]).iter().all(|switch| switch.on));
    }

    #[test]
    fn only_the_effects_whose_switch_changed_are_switched_each_in_its_place_in_the_engine() {
        let kept = switches_kept([true, false, true], &[true, true, true]);

        assert_eq!(switched(&kept, &[true, true, true]), Vec::new());
        assert_eq!(
            switched(&kept, &[true, false, false]),
            vec![(1, Switch { on: false, in_the_engine: None }), (2, Switch { on: false, in_the_engine: Some(1) })]
        );
    }

    #[test]
    fn the_places_of_a_chain_being_started_are_starting_but_those_already_running_the_same_effect() {
        let running = [Some("fake:quieter".to_string()), None];
        assert_eq!(places_starting(&[quieter(1), quieter(1), quieter(1)], &running), vec![1, 2]);
        assert_eq!(places_starting(&[PluginRef { id: "fake:louder".to_string(), state: Vec::new() }], &running), vec![0]);
    }
}
