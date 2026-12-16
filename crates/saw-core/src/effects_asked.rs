use crate::notation::quoted_name;
use crate::strip::MASTER_NAME;
use crate::{Command, PluginRef, Strip, StripKey, TrackId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MoveRefused {
    AlreadyLast,
    BetweenTheMasterAndATrack,
}

pub(crate) fn moving(strip: StripKey, place: usize, onto: StripKey, effects_onto: usize) -> Result<(Command, usize), MoveRefused> {
    let to_place = effects_onto - usize::from(onto == strip);
    if onto == strip && to_place == place {
        return Err(MoveRefused::AlreadyLast);
    }
    if (strip == StripKey::Master) != (onto == StripKey::Master) {
        return Err(MoveRefused::BetweenTheMasterAndATrack);
    }
    Ok((Command::MoveEffect { strip, place, to_strip: onto, to_place }, to_place))
}

pub(crate) struct EffectsAsked<'p> {
    pub key: StripKey,
    pub strip: &'p Strip,
    pub words: String,
}

impl<'p> EffectsAsked<'p> {
    pub(crate) fn on_the_track(track: TrackId, name: &str, strip: &'p Strip) -> Self {
        EffectsAsked { key: StripKey::Track(track), strip, words: format!("the track {}", quoted_name(name)) }
    }

    pub(crate) fn on_the_master(strip: &'p Strip) -> Self {
        EffectsAsked { key: StripKey::Master, strip, words: MASTER_NAME.to_string() }
    }

    pub(crate) fn next_place(&self) -> usize {
        self.strip.effects.len()
    }

    pub(crate) fn adding(&self, effect: PluginRef) -> Command {
        Command::AddEffect { strip: self.key, effect }
    }

    pub(crate) fn removing(&self, place: usize) -> Command {
        Command::RemoveEffect { strip: self.key, place }
    }

    pub(crate) fn switching(&self, place: usize, on: bool) -> Command {
        Command::SwitchEffect { strip: self.key, place, on }
    }
}
