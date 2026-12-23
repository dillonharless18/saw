use std::time::Duration;

use saw_core::{Command, ControlsChanged, PluginPlace, PluginRef, StripKey};
use saw_plugin_host::Parameter;

use crate::kept_helper::ControlsSet;

pub const ANSWER_ITS_WINDOW: &str =
    "A plugin that shows a window of its own while it loads, such as an update prompt, waits for your answer there. Restart it, then answer that window. Its settings are kept.";

pub const A_WINDOW_OPENS_WITHIN: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginNotice {
    pub strip: StripKey,
    pub words: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelperChanges<Key> {
    pub stop: Vec<Key>,
    pub start: Vec<Key>,
    pub restate: Vec<Key>,
}

impl<Key> Default for HelperChanges<Key> {
    fn default() -> Self {
        HelperChanges { stop: Vec::new(), start: Vec::new(), restate: Vec::new() }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlaceRead {
    pub strip: StripKey,
    pub place: PluginPlace,
    pub plugin: String,
    pub controls: Vec<Parameter>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnobGrabbed {
    pub strip: StripKey,
    pub place: usize,
    pub control: u32,
}

pub(crate) fn controls_changed(changed: ControlsSet, recorded: impl Fn(PluginRef) -> Command) -> ControlsChanged {
    ControlsChanged { window_edits: changed.edits.plugins.into_iter().map(&recorded).collect(), set: recorded(changed.set) }
}
