use std::io;

use saw_core::PluginRef;
use saw_engine::{Effect, Reverb};
use saw_plugin_host::{Found, PluginKind};

use crate::effect_start::{HeldBy, RunningEffect, StartsEffects};
use crate::plugin_helper::Starting;

pub const SAWS_REVERB: &str = "saw:reverb";
const SAW: &str = "SAW";

pub fn built_in_effects() -> Vec<Found> {
    vec![Found { id: SAWS_REVERB.to_string(), name: "Reverb".to_string(), maker: SAW.to_string(), kind: PluginKind::Effect, declared: vec!["Reverb".to_string()] }]
}

pub fn with_the_built_ins(found: Vec<Found>) -> Vec<Found> {
    built_in_effects().into_iter().chain(found).collect()
}

fn built_in_started(plugin: &PluginRef, sample_rate: u32) -> Option<Box<dyn Effect>> {
    match plugin.id.as_str() {
        SAWS_REVERB => Some(Box::new(Reverb::from_state(sample_rate, &plugin.state))),
        _ => None,
    }
}

pub struct BuiltInsFirst<'a, S> {
    pub sample_rate: u32,
    pub otherwise: &'a S,
}

impl<S: StartsEffects> StartsEffects for BuiltInsFirst<'_, S> {
    fn effect_started(&self, plugin: &PluginRef, starting: Starting) -> io::Result<RunningEffect> {
        match built_in_started(plugin, self.sample_rate) {
            Some(effect) => Ok(RunningEffect { effect, held_by: HeldBy::InProcess }),
            None => self.otherwise.effect_started(plugin, starting),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use saw_core::PluginRef;
    use saw_plugin_host::Deadline;

    use super::{BuiltInsFirst, SAWS_REVERB};
    use crate::effect_start::{HeldBy, StartsEffects};
    use crate::plugin_helpers::{HelperStart, PLUGINS_START_WITHIN};

    const RATE: u32 = 48_000;

    fn with_no_helper_program() -> HelperStart {
        HelperStart { program: PathBuf::from("/no/such/saw-plugin-helper"), sample_rate: RATE, deadline: Deadline::SharedInEachCallback, starts_within: PLUGINS_START_WITHIN }
    }

    #[test]
    fn saws_reverb_starts_in_process_with_no_plugin_helper() {
        let helpers = with_no_helper_program();
        let start = BuiltInsFirst { sample_rate: RATE, otherwise: &helpers };

        let started = start.effect_started(&PluginRef { id: SAWS_REVERB.to_string(), state: vec![30, 100] }, helpers.starting()).expect("SAW's Reverb needs no helper");

        assert!(matches!(started.held_by, HeldBy::InProcess));
        assert_eq!(started.effect.latency_frames(), 0);
    }

    #[test]
    fn any_other_effect_is_started_by_the_plugin_helper() {
        let helpers = with_no_helper_program();
        let start = BuiltInsFirst { sample_rate: RATE, otherwise: &helpers };

        let started = start.effect_started(&PluginRef { id: "fake:quieter".to_string(), state: Vec::new() }, helpers.starting());

        assert!(started.is_err(), "with no helper program, a plugin cannot start");
    }
}
