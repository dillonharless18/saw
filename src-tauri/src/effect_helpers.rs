use std::io;

use saw_core::{Command, ControlsChanged, PluginPlace, PluginRef, Project, Track, TrackId};
use saw_engine::Effect;
use saw_plugin_host::link::Helper;
use saw_plugin_host::{Found, Parameter, Pressed, Reply, Request, Setting};

use crate::for_the_engine::PlaysPlugins;
use crate::helper_starts::Wanted;
use crate::kept_helper::{Helping, KeptHelper, Latency, News, Restating};
use crate::plugin_helper::{EffectInAHelper, asked_within};
use crate::plugin_helpers::{A_WINDOW_OPENS_WITHIN, HelperChanges, HelperStart, PlaceRead, PluginNotice, Starting, controls_changed};
use crate::plugin_scan::name_of;
use crate::track_of;

pub fn effect_stopped_notice(effect: &str, track: &Track) -> String {
    format!("The effect “{effect}” on “{}” stopped, so that track is silent. Restart it to hear it again.", track.name)
}

pub fn effect_not_started_notice(effect: &str, track: &Track, why: &str) -> String {
    format!(
        "The effect “{effect}” on “{}” is missing or could not start ({why}), so the track plays without it. Its settings are kept for when it can start. Restart it to try again.",
        track.name
    )
}

type Chain<'a> = (TrackId, &'a [PluginRef]);

fn same_effects(one: &[PluginRef], other: &[PluginRef]) -> bool {
    one.len() == other.len() && one.iter().zip(other).all(|(one, other)| one.id == other.id)
}

fn chain_on<'a>(chains: &[Chain<'a>], track: TrackId) -> Option<&'a [PluginRef]> {
    chains.iter().find(|(there, _)| *there == track).map(|(_, effects)| *effects)
}

pub fn chain_changes(kept: &[Chain<'_>], wanted: &[Chain<'_>]) -> HelperChanges {
    HelperChanges {
        stop: kept.iter().filter(|(track, _)| chain_on(wanted, *track).is_none()).map(|(track, _)| *track).collect(),
        start: wanted.iter().filter(|(track, effects)| !chain_on(kept, *track).is_some_and(|kept| same_effects(kept, effects))).map(|(track, _)| *track).collect(),
        restate: kept
            .iter()
            .filter(|(track, effects)| chain_on(wanted, *track).is_some_and(|wanted| same_effects(effects, wanted) && *effects != wanted))
            .map(|(track, _)| *track)
            .collect(),
    }
}

pub fn effects_wanted(project: &Project) -> Vec<Chain<'_>> {
    project.tracks().iter().filter(|track| !track.effects.is_empty()).map(|track| (track.id, track.effects.as_slice())).collect()
}

fn chains_wanted(project: &Project, tracks: impl IntoIterator<Item = TrackId>) -> Vec<Wanted> {
    tracks.into_iter().map(|track| Wanted::Effects(track, effects_of(project, track).to_vec())).collect()
}

pub fn effects_of(project: &Project, track: TrackId) -> &[PluginRef] {
    track_of(project, track).map_or(&[], |track| track.effects.as_slice())
}

type KeptEffect = KeptHelper<Latency>;

pub type EffectBegun = (PluginRef, io::Result<(Helper, EffectInAHelper)>);

pub fn chain_started(start: &HelperStart, effects: &[PluginRef], starting: Starting) -> Vec<EffectBegun> {
    effects.iter().map(|plugin| (plugin.clone(), start.started_effect_within(plugin, starting))).collect()
}

struct KeptChain {
    track: TrackId,
    effects: Vec<KeptEffect>,
    latency_changed: bool,
}

fn given_the_state(kept: &mut KeptEffect, wanted: &PluginRef, starting: Starting) -> bool {
    if kept.plugin.state == wanted.state {
        return true;
    }
    match kept.restated(wanted, starting.a_plugin_by()) {
        Restating::Taken => true,
        Restating::Refused => false,
        Restating::NotRunning => {
            kept.plugin = wanted.clone();
            true
        }
    }
}

fn no_effect_window(track: TrackId, place: usize) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, format!("track {} has no running effect in place {} to show", track.0, place + 1))
}

fn no_effect_in(track: TrackId, place: usize) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, format!("track {} has no effect in place {}", track.0, place + 1))
}

#[derive(Default)]
pub struct EffectHelpers {
    chains: Vec<KeptChain>,
}

impl EffectHelpers {
    pub fn kept_chain(&mut self, track: TrackId, begun: Vec<EffectBegun>, engine: &mut impl PlaysPlugins) {
        let mut chain: Vec<Box<dyn Effect>> = Vec::new();
        let mut kept = Vec::new();
        for (plugin, started) in begun {
            let helping = match started {
                Ok((helper, effect)) => {
                    let reported = effect.latency_frames();
                    chain.push(Box::new(effect));
                    Helping::Running { helper, reported }
                }
                Err(error) => Helping::NotStarted(error.to_string()),
            };
            kept.push(KeptEffect::new(plugin, helping));
        }
        engine.put_effects_on(track, chain);
        self.chains.retain(|chain| chain.track != track);
        if !kept.is_empty() {
            self.chains.push(KeptChain { track, effects: kept, latency_changed: false });
        }
    }

    pub fn planned(&mut self, project: &Project, engine: &mut impl PlaysPlugins, starting: Starting) -> Vec<Wanted> {
        let kept: Vec<(TrackId, Vec<PluginRef>)> = self.chains.iter().map(|chain| (chain.track, chain.effects.iter().map(|kept| kept.plugin.clone()).collect())).collect();
        let kept: Vec<Chain<'_>> = kept.iter().map(|(track, effects)| (*track, effects.as_slice())).collect();
        let changes = chain_changes(&kept, &effects_wanted(project));
        for track in changes.stop {
            engine.put_effects_on(track, Vec::new());
            self.chains.retain(|chain| chain.track != track);
        }
        let refused: Vec<TrackId> = changes.restate.into_iter().filter(|&track| !self.restated(project, track, starting)).collect();
        let latency_changed: Vec<TrackId> = self.chains.iter().filter(|chain| chain.latency_changed && !changes.start.contains(&chain.track)).map(|chain| chain.track).collect();
        chains_wanted(project, changes.start.into_iter().chain(refused).chain(latency_changed))
    }

    fn restated(&mut self, project: &Project, track: TrackId, starting: Starting) -> bool {
        let Some(chain) = self.chains.iter_mut().find(|chain| chain.track == track) else { return true };
        chain.effects.iter_mut().zip(effects_of(project, track)).fold(true, |taken, (kept, wanted)| given_the_state(kept, wanted, starting) && taken)
    }

    pub fn already_running(&mut self, track: TrackId, effects: &[PluginRef]) -> bool {
        self.chains.iter_mut().find(|chain| chain.track == track).is_some_and(|chain| {
            !chain.latency_changed && chain.effects.iter().map(|kept| &kept.plugin).eq(effects) && !chain.effects.iter_mut().any(KeptEffect::is_down)
        })
    }

    pub fn is_down(&mut self, track: TrackId) -> bool {
        self.chains.iter_mut().filter(|chain| chain.track == track).flat_map(|chain| &mut chain.effects).any(KeptEffect::is_down)
    }

    fn kept_effect(&mut self, track: TrackId, place: usize) -> Option<&mut KeptEffect> {
        self.chains.iter_mut().find(|chain| chain.track == track)?.effects.get_mut(place)
    }

    pub fn open_window(&mut self, track: TrackId, place: usize, title: &str) -> io::Result<()> {
        let Some(helper) = self.kept_effect(track, place).and_then(KeptEffect::running) else { return Err(no_effect_window(track, place)) };
        let opening = Request::OpenWindow { title: title.to_string() };
        asked_within(helper, &opening, A_WINDOW_OPENS_WITHIN, |reply| matches!(reply, Reply::WindowOpened).then_some(()))
    }

    pub fn controls_of(&mut self, track: TrackId, place: usize) -> io::Result<Vec<Parameter>> {
        self.kept_effect(track, place).ok_or_else(|| no_effect_in(track, place))?.controls()
    }

    pub fn set_controls(&mut self, track: TrackId, place: usize, settings: &[Setting]) -> io::Result<ControlsChanged> {
        let chain = self.chains.iter_mut().find(|chain| chain.track == track).ok_or_else(|| no_effect_in(track, place))?;
        let changed = chain.effects.get_mut(place).ok_or_else(|| no_effect_in(track, place))?.controls_set(settings)?;
        chain.latency_changed |= changed.edits.reported_changed;
        Ok(controls_changed(changed, |effect| Command::SetTrackEffect { track, place, effect }))
    }

    pub fn window_edits(&mut self) -> Vec<Command> {
        let mut edits = Vec::new();
        for chain in &mut self.chains {
            for (place, kept) in chain.effects.iter_mut().enumerate() {
                let made = kept.edits();
                chain.latency_changed |= made.reported_changed;
                edits.extend(made.plugins.into_iter().map(|effect| Command::SetTrackEffect { track: chain.track, place, effect }));
            }
        }
        edits
    }

    pub fn controls_known(&mut self) -> Vec<PlaceRead> {
        let mut known = Vec::new();
        for chain in &mut self.chains {
            for (place, kept) in chain.effects.iter_mut().enumerate() {
                if let Some(controls) = kept.controls_known() {
                    known.push(PlaceRead { track: chain.track, place: PluginPlace::Effect(place), plugin: kept.plugin.id.clone(), controls });
                }
            }
        }
        known
    }

    pub fn window_keys(&mut self) -> Vec<Pressed> {
        self.chains.iter_mut().flat_map(|chain| &mut chain.effects).flat_map(KeptEffect::keys).collect()
    }

    pub fn running(&mut self) -> impl Iterator<Item = &mut Helper> {
        self.chains.iter_mut().flat_map(|chain| &mut chain.effects).filter_map(KeptEffect::running)
    }

    pub fn missing(&self) -> Vec<(TrackId, usize)> {
        let not_started = |chain: &KeptChain| {
            let track = chain.track;
            chain.effects.iter().enumerate().filter(|(_, kept)| kept.is_not_started()).map(move |(place, _)| (track, place)).collect::<Vec<_>>()
        };
        self.chains.iter().flat_map(not_started).collect()
    }

    pub fn found(&self, project: &Project, found: &[Found]) -> Vec<Wanted> {
        let is_found = |plugin: &PluginRef| found.iter().any(|found| found.id == plugin.id);
        let now_found = self.chains.iter().filter(|chain| chain.effects.iter().any(|kept| kept.is_not_started() && is_found(&kept.plugin))).map(|chain| chain.track);
        chains_wanted(project, now_found)
    }

    pub fn newly_stopped(&mut self, project: &Project, found: &[Found]) -> Vec<PluginNotice> {
        let mut notices = Vec::new();
        for chain in &mut self.chains {
            let track = chain.track;
            for (plugin, news) in chain.effects.iter_mut().filter_map(KeptEffect::untold) {
                let effect = name_of(found, &plugin.id);
                let words = track_of(project, track).map(|on| match news {
                    News::Stopped => effect_stopped_notice(effect, on),
                    News::NotStarted(why) => effect_not_started_notice(effect, on, why),
                });
                notices.extend(words.map(|words| PluginNotice { track, words }));
            }
        }
        notices
    }
}

#[cfg(test)]
mod tests {
    use saw_core::{PluginRef, Project, Sound, TimeSignature, TrackId};

    use super::{chain_changes, effect_not_started_notice, effect_stopped_notice};
    use crate::plugin_helpers::HelperChanges;

    fn quieter(state: u8) -> PluginRef {
        PluginRef { id: "fake:quieter".to_string(), state: vec![state] }
    }

    fn lowpass() -> PluginRef {
        PluginRef { id: "au:aufx:lpas:appl".to_string(), state: Vec::new() }
    }

    #[test]
    fn the_notice_names_the_effect_that_stopped_and_its_track() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let id = project.add_track_playing("Strings", Sound::Synth);
        let track = project.tracks().iter().find(|t| t.id == id).expect("the track just added");
        assert_eq!(effect_stopped_notice("AULowpass", track), "The effect “AULowpass” on “Strings” stopped, so that track is silent. Restart it to hear it again.");
        assert_eq!(
            effect_not_started_notice("AULowpass", track, "no such plugin"),
            "The effect “AULowpass” on “Strings” is missing or could not start (no such plugin), so the track plays without it. Its settings are kept for when it can start. Restart it to try again."
        );
    }

    #[test]
    fn a_chain_kept_and_wanted_alike_changes_nothing() {
        let chain = [quieter(1), lowpass()];
        assert_eq!(chain_changes(&[(TrackId(1), &chain)], &[(TrackId(1), &chain)]), HelperChanges::default());
    }

    #[test]
    fn a_chain_newly_wanted_is_started_and_one_no_longer_wanted_is_taken_off() {
        let chain = [quieter(1)];
        assert_eq!(
            chain_changes(&[(TrackId(1), &chain)], &[(TrackId(2), &chain)]),
            HelperChanges { stop: vec![TrackId(1)], start: vec![TrackId(2)], restate: Vec::new() }
        );
    }

    #[test]
    fn a_chain_with_an_effect_added_removed_or_moved_is_started_again_whole() {
        let (one, two, moved) = ([quieter(1)], [quieter(1), lowpass()], [lowpass(), quieter(1)]);
        let started_again = HelperChanges { stop: Vec::new(), start: vec![TrackId(1)], restate: Vec::new() };
        assert_eq!(chain_changes(&[(TrackId(1), &one)], &[(TrackId(1), &two)]), started_again);
        assert_eq!(chain_changes(&[(TrackId(1), &two)], &[(TrackId(1), &one)]), started_again);
        assert_eq!(chain_changes(&[(TrackId(1), &two)], &[(TrackId(1), &moved)]), started_again);
    }

    #[test]
    fn a_chain_whose_effects_keep_but_whose_states_change_is_given_the_states() {
        let (kept, wanted) = ([lowpass(), quieter(1)], [lowpass(), quieter(2)]);
        assert_eq!(
            chain_changes(&[(TrackId(1), &kept)], &[(TrackId(1), &wanted)]),
            HelperChanges { stop: Vec::new(), start: Vec::new(), restate: vec![TrackId(1)] }
        );
    }
}
