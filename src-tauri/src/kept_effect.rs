use std::io;

use saw_core::PluginRef;
use saw_plugin_host::{Parameter, Pressed, Setting};

use crate::built_in_effects::{BuiltInDial, built_in_controls, built_in_with};
use crate::effect_start::HeldBy;
use crate::plugin_helper::HeldByTheEngine;
use crate::plugin_knob_turns::StateWantedBack;
use crate::kept_helper::{Answered, ControlsSet, Edits, Helping, KeptHelper, Latency, Lent, Look, News, NotStarted, Taken, ToRestate, no_edits, not_running};

pub enum ToSet {
    Set(ControlsSet),
    Lent(Lent),
}

pub enum KeptEffect {
    Helped(KeptHelper<Latency>, StateWantedBack, HeldByTheEngine),
    InProcess { plugin: PluginRef, dial: BuiltInDial },
}

impl KeptEffect {
    pub fn of(plugin: PluginRef, held: io::Result<(HeldBy, Latency)>) -> KeptEffect {
        match held {
            Ok((HeldBy::AHelper(helper, wanted_back, held), reported)) => KeptEffect::Helped(KeptHelper::new(plugin, Helping::Running { helper, reported }), wanted_back, held),
            Ok((HeldBy::InProcess(dial), _)) => KeptEffect::InProcess { plugin, dial },
            Err(error) => KeptEffect::Helped(KeptHelper::new(plugin, Helping::NotStarted(NotStarted::of(&error))), StateWantedBack::default(), HeldByTheEngine::default()),
        }
    }

    pub fn plugin(&self) -> &PluginRef {
        match self {
            KeptEffect::Helped(kept, ..) => kept.plugin(),
            KeptEffect::InProcess { plugin, .. } => plugin,
        }
    }

    fn helped_mut(&mut self) -> Option<&mut KeptHelper<Latency>> {
        match self {
            KeptEffect::Helped(kept, ..) => Some(kept),
            KeptEffect::InProcess { .. } => None,
        }
    }

    fn helped(&self) -> Option<&KeptHelper<Latency>> {
        match self {
            KeptEffect::Helped(kept, ..) => Some(kept),
            KeptEffect::InProcess { .. } => None,
        }
    }

    pub fn is_held_by_the_engine(&self) -> bool {
        matches!(self, KeptEffect::Helped(_, _, held) if !held.is_let_go())
    }

    pub fn window_closed(&mut self) {
        if let Some(kept) = self.helped_mut() {
            kept.window_closed();
        }
    }

    pub fn is_lent(&self) -> bool {
        self.helped().is_some_and(KeptHelper::is_lent)
    }

    pub fn is_not_started(&self) -> bool {
        self.helped().is_some_and(KeptHelper::is_not_started)
    }

    pub fn took_too_long(&self) -> bool {
        self.helped().is_some_and(KeptHelper::took_too_long)
    }

    pub fn has_stopped(&mut self) -> bool {
        self.helped_mut().is_some_and(KeptHelper::has_stopped)
    }

    pub fn is_down(&mut self) -> bool {
        self.helped_mut().is_some_and(KeptHelper::is_down)
    }

    pub fn wants_a_restart(&mut self) -> bool {
        self.helped_mut().is_some_and(KeptHelper::wants_a_restart)
    }

    pub fn keys(&mut self) -> Vec<Pressed> {
        self.helped_mut().map(KeptHelper::keys).unwrap_or_default()
    }

    pub fn knobs_grabbed(&mut self) -> Vec<u32> {
        self.helped_mut().map(KeptHelper::knobs_grabbed).unwrap_or_default()
    }

    pub fn edits_seen(&mut self, look: Look) -> Edits {
        self.helped_mut().map_or_else(no_edits, |kept| kept.edits_seen(look))
    }

    pub fn lent_to_open_its_window(&mut self) -> io::Result<Lent> {
        self.helped_mut().ok_or_else(not_running)?.lent_to_open_its_window()
    }

    pub fn left_for_another_song(&mut self) {
        if let Some(kept) = self.helped_mut() {
            kept.left_for_another_song();
        }
    }

    pub fn state_in_doubt(&self) -> bool {
        self.helped().is_some_and(KeptHelper::state_in_doubt)
    }

    pub fn untold(&mut self) -> Option<(&PluginRef, News<'_>)> {
        self.helped_mut().and_then(KeptHelper::untold)
    }

    pub fn controls_known(&mut self) -> Option<Vec<Parameter>> {
        match self {
            KeptEffect::Helped(kept, ..) => kept.controls_known(),
            KeptEffect::InProcess { plugin, .. } => built_in_controls(plugin),
        }
    }

    pub fn controls(&mut self) -> io::Result<Vec<Parameter>> {
        match self {
            KeptEffect::Helped(kept, ..) => kept.controls(),
            KeptEffect::InProcess { plugin, .. } => built_in_controls(plugin).ok_or_else(not_running),
        }
    }

    pub fn lent_to_set(&mut self, settings: &[Setting]) -> io::Result<ToSet> {
        match self {
            KeptEffect::Helped(kept, ..) => kept.lend().map(ToSet::Lent),
            KeptEffect::InProcess { plugin, dial } => {
                *plugin = built_in_with(plugin, settings)?;
                dial.turned_to(plugin);
                Ok(ToSet::Set(ControlsSet { edits: no_edits(), set: plugin.clone() }))
            }
        }
    }

    pub fn lend(&mut self) -> io::Result<Lent> {
        self.helped_mut().ok_or_else(not_running)?.lend()
    }

    pub fn lent_as(&self, lent: &Lent) -> bool {
        self.helped().is_some_and(|kept| kept.lent_as(lent))
    }

    pub fn back(&mut self, lent: Lent, answered: Answered) -> Taken {
        self.helped_mut().map_or(Taken::Nothing, |kept| kept.back(lent, answered))
    }

    pub fn wants_reading(&mut self) -> bool {
        self.helped_mut().is_some_and(KeptHelper::wants_reading)
    }

    pub fn lent_to_give_its_state_back(&mut self) -> Option<(Lent, Vec<u8>)> {
        match self {
            KeptEffect::Helped(kept, wanted_back, _) if wanted_back.taken() => match kept.lend() {
                Ok(lent) => Some((lent, kept.plugin().state.clone())),
                Err(_) => {
                    wanted_back.raise();
                    None
                }
            },
            _ => None,
        }
    }

    pub fn heading_for(&self) -> &PluginRef {
        match self {
            KeptEffect::Helped(kept, ..) => kept.heading_for(),
            KeptEffect::InProcess { plugin, .. } => plugin,
        }
    }

    pub fn lent_to_restate(&mut self, wanted: &PluginRef) -> ToRestate {
        match self {
            KeptEffect::Helped(kept, ..) => match kept.lent_to_restate(wanted) {
                ToRestate::NotRunning => {
                    kept.keeps_for_when_it_can_start(wanted);
                    ToRestate::NothingToGive
                }
                restate => restate,
            },
            KeptEffect::InProcess { plugin, dial } => {
                dial.turned_to(wanted);
                *plugin = wanted.clone();
                ToRestate::NothingToGive
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use saw_core::PluginRef;
    use saw_plugin_host::Parameter;

    use super::{KeptEffect, ToSet};
    use crate::kept_helper::ToRestate;
    use crate::built_in_effects::{BuiltInsFirst, MIX, SIZE};
    use crate::effect_start::StartsEffects;
    use crate::kept_helper::{Edits, Look};
    use crate::testing::{saws_reverb, with_no_plugin_helper};

    const RATE: u32 = 48_000;

    fn reverb_at(state: Vec<u8>) -> PluginRef {
        PluginRef { state, ..saws_reverb() }
    }

    fn kept(plugin: PluginRef) -> KeptEffect {
        let helpers = with_no_plugin_helper(RATE);
        let started = BuiltInsFirst { sample_rate: RATE, otherwise: &helpers }.effect_started(&plugin, helpers.starting());
        KeptEffect::of(plugin, started.map(|running| (running.held_by, running.effect.latency_frames())))
    }

    fn values(controls: Option<Vec<Parameter>>) -> Vec<f32> {
        controls.expect("SAW's Reverb has controls").into_iter().map(|control| control.value).collect()
    }

    #[test]
    fn saws_reverb_is_kept_in_process_and_never_down_running_or_told_of() {
        let mut reverb = kept(reverb_at(vec![30, 70]));
        assert!(!reverb.is_down() && !reverb.is_not_started() && !reverb.took_too_long() && !reverb.has_stopped());
        assert!(reverb.lend().is_err());
        assert!(reverb.keys().is_empty());
        assert_eq!(reverb.edits_seen(Look::ByTheWatcher), Edits { plugins: Vec::new(), reported_changed: false });
        assert_eq!(reverb.edits_seen(Look::BeforeAnotherSong), Edits { plugins: Vec::new(), reported_changed: false });
        assert!(reverb.lent_to_open_its_window().is_err());
        reverb.left_for_another_song();
        assert!(!reverb.state_in_doubt());
        assert!(reverb.untold().is_none());
    }

    #[test]
    fn saws_reverbs_controls_are_read_from_its_state_and_set_controls_give_its_new_state() {
        let mut reverb = kept(reverb_at(vec![30, 70]));
        assert_eq!(values(reverb.controls_known()), vec![30.0, 70.0]);
        assert_eq!(values(reverb.controls().ok()), vec![30.0, 70.0]);

        let Ok(ToSet::Set(set)) = reverb.lent_to_set(&[(SIZE, 60.0), (MIX, 20.0)]) else { panic!("SAW's Reverb is set at once, lending nothing") };

        assert_eq!(set.set.state, vec![60, 20]);
        assert_eq!(set.edits, Edits { plugins: Vec::new(), reported_changed: false });
        assert_eq!(reverb.plugin().state, vec![60, 20]);
        assert!(reverb.lent_to_set(&[(7, 1.0)]).is_err());
        assert_eq!(reverb.plugin().state, vec![60, 20]);
    }

    #[test]
    fn saws_reverb_takes_any_state_given_back() {
        let mut reverb = kept(reverb_at(vec![30, 70]));
        assert!(matches!(reverb.lent_to_restate(&reverb_at(vec![10, 90])), ToRestate::NothingToGive));
        assert_eq!(reverb.plugin().state, vec![10, 90]);
    }

    #[test]
    fn an_effect_that_did_not_start_is_helped_not_started_and_takes_a_state_given_back_for_when_it_can() {
        let mut quieter = kept(PluginRef { id: "fake:quieter".to_string(), state: vec![1] });
        assert!(quieter.is_not_started() && quieter.is_down());
        assert!(matches!(quieter.lent_to_restate(&PluginRef { id: "fake:quieter".to_string(), state: vec![2] }), ToRestate::NothingToGive));
        assert_eq!(quieter.plugin().state, vec![2]);
    }
}
