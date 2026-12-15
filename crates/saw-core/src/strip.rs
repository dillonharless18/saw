use std::fmt;

use crate::mix::{is_on_the_fader, set_reporting_change};
use crate::{BusId, CommandError, Pan, PluginRef, Project, REST_VOLUME, ReverbSend, TrackId};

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
}

impl fmt::Display for StripKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StripKey::Track(track) => write!(f, "track {}", track.0),
            StripKey::Bus(bus) => write!(f, "bus {}", bus.0),
            StripKey::Master => write!(f, "the master"),
        }
    }
}

impl Project {
    pub fn strip(&self, key: StripKey) -> Option<&Strip> {
        match key {
            StripKey::Track(track) => self.tracks().iter().find(|there| there.id == track).map(|track| &track.strip),
            StripKey::Bus(bus) => self.bus_with(bus).map(|bus| &bus.strip),
            StripKey::Master => None,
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
}
