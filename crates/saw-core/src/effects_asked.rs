use crate::notation::quoted_name;
use crate::strip::MASTER_NAME;
use crate::{Command, PluginRef, Strip, TrackId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EffectsOwner {
    Track(TrackId),
    Master,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MoveRefused {
    AlreadyLast,
    BetweenTheMasterAndATrack,
}

impl EffectsOwner {
    pub(crate) fn adding(self, effect: PluginRef) -> Command {
        match self {
            EffectsOwner::Track(track) => Command::AddTrackEffect { track, effect },
            EffectsOwner::Master => Command::AddMasterEffect { effect },
        }
    }

    pub(crate) fn removing(self, place: usize) -> Command {
        match self {
            EffectsOwner::Track(track) => Command::RemoveTrackEffect { track, place },
            EffectsOwner::Master => Command::RemoveMasterEffect { place },
        }
    }

    pub(crate) fn switching(self, place: usize, on: bool) -> Command {
        match self {
            EffectsOwner::Track(track) => Command::SwitchTrackEffect { track, place, on },
            EffectsOwner::Master => Command::SwitchMasterEffect { place, on },
        }
    }

    pub(crate) fn moving(self, place: usize, onto: EffectsOwner, effects_onto: usize) -> Result<(Command, usize), MoveRefused> {
        let to_place = effects_onto - usize::from(onto == self);
        if onto == self && to_place == place {
            return Err(MoveRefused::AlreadyLast);
        }
        match (self, onto) {
            (EffectsOwner::Track(track), EffectsOwner::Track(to_track)) => Ok((Command::MoveTrackEffect { track, place, to_track, to_place }, to_place)),
            (EffectsOwner::Master, EffectsOwner::Master) => Ok((Command::MoveMasterEffect { place, to_place }, to_place)),
            (EffectsOwner::Track(_), EffectsOwner::Master) | (EffectsOwner::Master, EffectsOwner::Track(_)) => Err(MoveRefused::BetweenTheMasterAndATrack),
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

    pub(crate) fn on_the_master(strip: &'p Strip) -> Self {
        EffectsAsked { owner: EffectsOwner::Master, strip, words: MASTER_NAME.to_string() }
    }

    pub(crate) fn next_place(&self) -> usize {
        self.strip.effects.len()
    }
}
