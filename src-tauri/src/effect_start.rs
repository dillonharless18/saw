use std::io;

use saw_core::PluginRef;
use saw_engine::Effect;
use saw_plugin_host::link::Helper;

use crate::plugin_helpers::{HelperStart, Starting};

pub enum HeldBy {
    AHelper(Helper),
}

pub struct RunningEffect {
    pub effect: Box<dyn Effect>,
    pub held_by: HeldBy,
}

pub trait StartsEffects {
    fn effect_started(&self, effect: &PluginRef, starting: Starting) -> io::Result<RunningEffect>;
}

impl StartsEffects for HelperStart {
    fn effect_started(&self, effect: &PluginRef, starting: Starting) -> io::Result<RunningEffect> {
        let (helper, effect) = self.started_effect_within(effect, starting)?;
        Ok(RunningEffect { effect: Box::new(effect), held_by: HeldBy::AHelper(helper) })
    }
}
