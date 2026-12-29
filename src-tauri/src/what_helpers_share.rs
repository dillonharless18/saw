use std::time::Duration;

use saw_core::{Command, ControlsChanged, PluginRef, HeldIn, StripKey, TrackId};
use saw_plugin_host::Parameter;

use crate::kept_helper::{ControlsSet, Lent};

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

impl<Key: Copy + PartialEq> HelperChanges<Key> {
    pub fn restating_too(&self, in_doubt: impl IntoIterator<Item = Key>) -> Vec<Key> {
        let doubted = in_doubt.into_iter().filter(|key| !self.restate.contains(key) && !self.start.contains(key) && !self.stop.contains(key));
        self.restate.iter().copied().chain(doubted).collect()
    }
}

impl<Key> Default for HelperChanges<Key> {
    fn default() -> Self {
        HelperChanges { stop: Vec::new(), start: Vec::new(), restate: Vec::new() }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginRead {
    pub held_in: HeldIn,
    pub plugin: String,
    pub controls: Vec<Parameter>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnobGrabbed {
    pub strip: StripKey,
    pub place: usize,
    pub control: u32,
}

pub(crate) fn setting_the_effect(strip: StripKey, place: usize, effect: PluginRef) -> Command {
    Command::SetEffect { strip, place, effect }
}

pub(crate) fn controls_changed(changed: ControlsSet, recorded: impl Fn(PluginRef) -> Command) -> ControlsChanged {
    ControlsChanged { window_edits: changed.edits.plugins.into_iter().map(&recorded).collect(), set: recorded(changed.set) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelperAt {
    Instrument(TrackId),
    Effect(StripKey, usize),
}

impl HelperAt {
    pub fn strip(self) -> StripKey {
        match self {
            HelperAt::Instrument(track) => StripKey::Track(track),
            HelperAt::Effect(strip, _) => strip,
        }
    }

    pub fn is_an_effect_on(self, strip: StripKey) -> bool {
        matches!(self, HelperAt::Effect(on, _) if on == strip)
    }
}

pub enum SetOrLent {
    Set(Box<ControlsChanged>),
    Lent(Lent),
}

#[cfg(test)]
mod tests {
    use super::HelperChanges;

    #[test]
    fn helpers_in_doubt_are_restated_too_once_each_unless_started_or_stopped() {
        let changes = HelperChanges { stop: vec![1], start: vec![2], restate: vec![3] };

        assert_eq!(changes.restating_too([1, 2, 3, 4]), vec![3, 4]);
        assert_eq!(changes.restating_too([]), vec![3]);
    }
}
