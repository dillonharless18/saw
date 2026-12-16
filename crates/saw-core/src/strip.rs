use std::fmt;

use crate::mix::{is_on_the_fader, set_reporting_change};
use crate::{BusId, CommandError, Pan, PluginRef, Project, REST_VOLUME, ReverbSend, Send, TrackId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StripKey {
    Track(TrackId),
    Bus(BusId),
    Master,
}

impl StripKey {
    pub fn track(self) -> Option<TrackId> {
        match self {
            StripKey::Track(track) => Some(track),
            StripKey::Bus(_) | StripKey::Master => None,
        }
    }

    pub fn bus(self) -> Option<BusId> {
        match self {
            StripKey::Bus(bus) => Some(bus),
            StripKey::Track(_) | StripKey::Master => None,
        }
    }
}

impl fmt::Display for StripKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StripKey::Track(track) => write!(f, "track {}", track.0),
            StripKey::Bus(bus) => write!(f, "bus {}", bus.0),
            StripKey::Master => f.write_str(MASTER_WORDS),
        }
    }
}

impl Project {
    pub fn strip(&self, key: StripKey) -> Option<&Strip> {
        self.strip_named(key).map(|(_, strip)| strip)
    }

    pub fn strip_name(&self, key: StripKey) -> Option<&str> {
        self.strip_named(key).map(|(name, _)| name)
    }

    pub(crate) fn strip_named(&self, key: StripKey) -> Option<(&str, &Strip)> {
        match key {
            StripKey::Track(track) => self.tracks().iter().find(|there| there.id == track).map(|track| (track.name.as_str(), &track.strip)),
            StripKey::Bus(bus) => self.bus_with(bus).map(|bus| (bus.name.as_str(), &bus.strip)),
            StripKey::Master => Some((MASTER_NAME, &self.master)),
        }
    }

    pub(crate) fn strip_mut(&mut self, key: StripKey) -> Result<(&str, &mut Strip), CommandError> {
        match key {
            StripKey::Track(track) => {
                let on = self.tracks.iter_mut().find(|there| there.id == track).ok_or(CommandError::UnknownTrack(track))?;
                Ok((&on.name, &mut on.strip))
            }
            StripKey::Bus(bus) => {
                let on = self.buses.iter_mut().find(|there| there.id == bus).ok_or(CommandError::UnknownBus(bus))?;
                Ok((&on.name, &mut on.strip))
            }
            StripKey::Master => Ok((MASTER_NAME, &mut self.master)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StripSetting {
    Muted(bool),
    Soloed(bool),
    Volume(f32),
}

impl Strip {
    pub(crate) fn volume_percent(&self) -> u8 {
        (self.volume / REST_VOLUME * 100.0).round() as u8
    }

    pub(crate) fn set(&mut self, setting: StripSetting) -> Result<bool, CommandError> {
        Ok(match setting {
            StripSetting::Muted(muted) => set_reporting_change(&mut self.muted, muted),
            StripSetting::Soloed(soloed) => set_reporting_change(&mut self.soloed, soloed),
            StripSetting::Volume(volume) => {
                if !is_on_the_fader(volume) {
                    return Err(CommandError::BadVolume);
                }
                set_reporting_change(&mut self.volume, volume)
            }
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Strip {
    pub muted: bool,
    pub soloed: bool,
    pub volume: f32,
    pub pan: Pan,
    pub reverb_send: ReverbSend,
    pub effects: Vec<PluginRef>,
    pub effects_on: Vec<bool>,
    pub sends: Vec<Send>,
}

impl Strip {
    pub const AT_REST: Strip = Strip {
        muted: false,
        soloed: false,
        volume: REST_VOLUME,
        pan: Pan::CENTRE,
        reverb_send: ReverbSend::NONE,
        effects: Vec::new(),
        effects_on: Vec::new(),
        sends: Vec::new(),
    };

    pub fn effects_switched(&self) -> impl Iterator<Item = (&PluginRef, bool)> {
        self.effects.iter().zip(self.effects_on.iter().copied())
    }

    pub(crate) fn put_effect(&mut self, place: usize, effect: PluginRef, on: bool) {
        self.effects.insert(place, effect);
        self.effects_on.insert(place, on);
    }

    pub(crate) fn took_effect(&mut self, place: usize) -> (PluginRef, bool) {
        (self.effects.remove(place), self.effects_on.remove(place))
    }

    pub(crate) fn effect_place(&self, owner: &str, place: usize) -> Result<usize, CommandError> {
        (place < self.effects.len()).then_some(place).ok_or_else(|| no_effect_there(owner, place))
    }

    pub(crate) fn put_effect_back(&mut self, owner: &str, place: usize, effect: PluginRef, on: bool) -> Result<(), CommandError> {
        if effect.has_no_id() {
            return Err(CommandError::NoPluginId);
        }
        if place > self.effects.len() {
            return Err(no_effect_there(owner, place));
        }
        self.put_effect(place, effect, on);
        Ok(())
    }

    pub(crate) fn take_effect(&mut self, owner: &str, place: usize) -> Result<(usize, PluginRef, bool), CommandError> {
        let place = self.effect_place(owner, place)?;
        let (effect, on) = self.took_effect(place);
        Ok((place, effect, on))
    }

    pub(crate) fn set_effect(&mut self, owner: &str, place: usize, effect: PluginRef) -> Result<PluginRef, CommandError> {
        let place = self.effect_place(owner, place)?;
        let there = &self.effects[place];
        if there.id != effect.id {
            return Err(CommandError::AnotherEffectThere { name: owner.to_string(), place, there: there.id.clone(), given: effect.id });
        }
        Ok(std::mem::replace(&mut self.effects[place], effect))
    }

    pub(crate) fn switch_effect(&mut self, owner: &str, place: usize, on: bool) -> Result<bool, CommandError> {
        let place = self.effect_place(owner, place)?;
        Ok(std::mem::replace(&mut self.effects_on[place], on))
    }
}

pub(crate) const MASTER_NAME: &str = "Master";
pub(crate) const MASTER_WORDS: &str = "the master";

pub(crate) fn no_effect_there(owner: &str, place: usize) -> CommandError {
    CommandError::NoEffectThere { name: owner.to_string(), place }
}
