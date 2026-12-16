use crate::notation::quoted_name;
use crate::strip::MASTER_NAME;
use crate::{BusId, Command, PluginRef, Strip, StripKey, TrackId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MoveRefused {
    AlreadyLast,
    BetweenTheMasterAndATrack,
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

    pub(crate) fn on_the_bus(bus: BusId, name: &str, strip: &'p Strip) -> Self {
        EffectsAsked { key: StripKey::Bus(bus), strip, words: format!("the bus {}", quoted_name(name)) }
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

    pub(crate) fn moving(&self, place: usize, onto: &EffectsAsked<'_>) -> Result<(Command, usize), MoveRefused> {
        let (strip, onto_strip) = (self.key, onto.key);
        let to_place = onto.next_place() - usize::from(onto_strip == strip);
        if onto_strip == strip && to_place == place {
            return Err(MoveRefused::AlreadyLast);
        }
        if (strip == StripKey::Master) != (onto_strip == StripKey::Master) {
            return Err(MoveRefused::BetweenTheMasterAndATrack);
        }
        Ok((Command::MoveEffect { strip, place, to_strip: onto_strip, to_place }, to_place))
    }

    pub(crate) fn switching(&self, place: usize, on: bool) -> Command {
        Command::SwitchEffect { strip: self.key, place, on }
    }
}
