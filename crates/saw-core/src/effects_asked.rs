use crate::notation::quoted_name;
use crate::{Command, PluginRef, Strip, TrackId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EffectsOwner {
    Track(TrackId),
}

impl EffectsOwner {
    pub(crate) fn adding(self, effect: PluginRef) -> Command {
        match self {
            EffectsOwner::Track(track) => Command::AddTrackEffect { track, effect },
        }
    }

    pub(crate) fn removing(self, place: usize) -> Command {
        match self {
            EffectsOwner::Track(track) => Command::RemoveTrackEffect { track, place },
        }
    }

    pub(crate) fn switching(self, place: usize, on: bool) -> Command {
        match self {
            EffectsOwner::Track(track) => Command::SwitchTrackEffect { track, place, on },
        }
    }
}

pub(crate) struct EffectsAsked<'p> {
    pub owner: EffectsOwner,
    pub strip: &'p Strip,
    pub words: String,
}

impl<'p> EffectsAsked<'p> {
    pub(crate) fn on_the_track(track: TrackId, name: &str, strip: &'p Strip) -> Self {
        EffectsAsked { owner: EffectsOwner::Track(track), strip, words: format!("the track {}", quoted_name(name)) }
    }

    pub(crate) fn next_place(&self) -> usize {
        self.strip.effects.len()
    }
}
