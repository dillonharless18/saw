use std::io;

use saw_core::PluginRef;
use saw_engine::Effect;
use saw_plugin_host::link::Helper;

use crate::built_in_effects::BuiltInDial;
use crate::plugin_knob_turns::StateWantedBack;
use crate::plugin_helper::{HeldByTheEngine, Starting};

pub enum HeldBy {
    AHelper(Helper, StateWantedBack, HeldByTheEngine),
    InProcess(BuiltInDial),
}

pub struct RunningEffect {
    pub effect: Box<dyn Effect>,
    pub held_by: HeldBy,
}

pub trait StartsEffects {
    fn effect_started(&self, plugin: &PluginRef, starting: Starting) -> io::Result<RunningEffect>;
}
