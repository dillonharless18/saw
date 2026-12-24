use std::fmt;

use crate::mix::{is_on_the_fader, set_reporting_change};
use crate::{BusId, CommandError, ControlId, Curve, KnobCurve, Pan, PluginRef, Project, REST_VOLUME, Send, TrackId};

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
            StripKey::Master => f.write_str(MASTER_WORDS),
        }
    }
}

pub const MAX_EFFECTS: usize = 4096;
pub const MAX_CURVES_ON_AN_EFFECT: usize = 128;

impl Project {
    pub fn effects_held(&self) -> usize {
        let on_tracks = self.tracks().iter().map(|track| &track.strip);
        let on_buses = self.buses().iter().map(|bus| &bus.strip);
        on_tracks.chain(on_buses).chain([&self.master]).map(|strip| strip.effects.len()).sum()
    }

    pub(crate) fn check_room_for_effects(&self, more: usize) -> Result<(), CommandError> {
        if self.effects_held().saturating_add(more) > MAX_EFFECTS {
            return Err(CommandError::TooManyEffects { max: MAX_EFFECTS });
        }
        Ok(())
    }

    pub fn strip(&self, key: StripKey) -> Option<&Strip> {
        self.strip_named(key).map(|(_, strip)| strip)
    }

    pub fn strip_keys(&self) -> impl Iterator<Item = StripKey> + '_ {
        let tracks = self.tracks().iter().map(|track| StripKey::Track(track.id));
        tracks.chain(self.buses().iter().map(|bus| StripKey::Bus(bus.id))).chain([StripKey::Master])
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
    pub effects: Vec<PluginRef>,
    pub effects_on: Vec<bool>,
    pub effect_slots: Vec<EffectSlot>,
    pub sends: Vec<Send>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EffectSlotId(pub u32);

impl fmt::Display for EffectSlotId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectSlot {
    pub id: EffectSlotId,
    pub curves: Vec<KnobCurve>,
}

static NO_CURVE: Curve = Curve::EMPTY;

impl EffectSlot {
    pub const fn new(id: EffectSlotId) -> EffectSlot {
        EffectSlot { id, curves: Vec::new() }
    }

    pub fn curve_of(&self, control: ControlId) -> &Curve {
        self.curves.iter().find(|knob| knob.control == control).map_or(&NO_CURVE, |knob| &knob.curve)
    }

    pub(crate) fn replace_curve_where_there_is_room(&mut self, control: ControlId, curve: Curve) -> Result<Curve, CommandError> {
        self.check_room_for_curve(control, &curve)?;
        Ok(self.replace_curve(control, curve))
    }

    fn check_room_for_curve(&self, control: ControlId, curve: &Curve) -> Result<(), CommandError> {
        let one_more = !curve.is_empty() && self.curve_of(control).is_empty();
        if one_more && self.curves.len() >= MAX_CURVES_ON_AN_EFFECT {
            return Err(CommandError::TooManyKnobCurves { max: MAX_CURVES_ON_AN_EFFECT });
        }
        Ok(())
    }

    pub(crate) fn replace_curve(&mut self, control: ControlId, curve: Curve) -> Curve {
        let place = self.curves.partition_point(|knob| knob.control < control);
        let was = match self.curves.get(place) {
            Some(knob) if knob.control == control => self.curves.remove(place).curve,
            _ => Curve::EMPTY,
        };
        if !curve.is_empty() {
            self.curves.insert(place, KnobCurve { control, curve });
        }
        was
    }
}

pub(crate) struct PlacedEffect {
    pub(crate) effect: PluginRef,
    pub(crate) on: bool,
    pub(crate) slot: EffectSlot,
}

impl Strip {
    pub const AT_REST: Strip = Strip {
        muted: false,
        soloed: false,
        volume: REST_VOLUME,
        pan: Pan::CENTRE,
        effects: Vec::new(),
        effects_on: Vec::new(),
        effect_slots: Vec::new(),
        sends: Vec::new(),
    };

    pub fn effects_switched(&self) -> impl Iterator<Item = (&PluginRef, bool)> {
        self.effects.iter().zip(self.effects_on.iter().copied())
    }

    pub(crate) fn put_effect(&mut self, place: usize, placed: PlacedEffect) {
        self.effects.insert(place, placed.effect);
        self.effects_on.insert(place, placed.on);
        self.effect_slots.insert(place, placed.slot);
    }

    pub(crate) fn took_effect(&mut self, place: usize) -> PlacedEffect {
        PlacedEffect { effect: self.effects.remove(place), on: self.effects_on.remove(place), slot: self.effect_slots.remove(place) }
    }

    pub(crate) fn effect_place(&self, owner: &str, place: usize) -> Result<usize, CommandError> {
        (place < self.effects.len()).then_some(place).ok_or_else(|| no_effect_there(owner, place))
    }

    pub(crate) fn put_effect_back(&mut self, owner: &str, place: usize, placed: PlacedEffect) -> Result<(), CommandError> {
        if placed.effect.has_no_id() {
            return Err(CommandError::NoPluginId);
        }
        if place > self.effects.len() {
            return Err(no_effect_there(owner, place));
        }
        self.put_effect(place, placed);
        Ok(())
    }

    pub(crate) fn take_effect(&mut self, owner: &str, place: usize) -> Result<(usize, PlacedEffect), CommandError> {
        let place = self.effect_place(owner, place)?;
        Ok((place, self.took_effect(place)))
    }

    pub(crate) fn set_effect(&mut self, owner: &str, place: usize, effect: PluginRef) -> Result<PluginRef, CommandError> {
        let place = self.effect_place(owner, place)?;
        let there = &self.effects[place];
        if there.id != effect.id {
            return Err(CommandError::AnotherEffectThere { name: owner.to_string(), place, there: there.id.clone(), given: effect.id });
        }
        Ok(std::mem::replace(&mut self.effects[place], effect))
    }

    pub(crate) fn replace_effect(&mut self, owner: &str, place: usize, effect: PluginRef, curves: Vec<KnobCurve>) -> Result<(PluginRef, Vec<KnobCurve>), CommandError> {
        let place = self.effect_place(owner, place)?;
        if effect.has_no_id() {
            return Err(CommandError::NoPluginId);
        }
        if self.effects[place].id == effect.id {
            return Err(CommandError::SameEffectThere { name: owner.to_string(), place, id: effect.id });
        }
        let was = std::mem::replace(&mut self.effects[place], effect);
        let curves_were = std::mem::replace(&mut self.effect_slots[place].curves, curves);
        Ok((was, curves_were))
    }

    pub(crate) fn check_effects_in_step(&self, owner: &str) -> Result<(), CommandError> {
        let effects = self.effects.len();
        if self.effects_on.len() != effects || self.effect_slots.len() != effects {
            return Err(CommandError::EffectsOutOfStep { name: owner.to_string() });
        }
        Ok(())
    }

    pub fn effect_slot(&self, id: EffectSlotId) -> Option<&EffectSlot> {
        self.effect_slots.iter().find(|slot| slot.id == id)
    }

    pub fn place_of_slot(&self, id: EffectSlotId) -> Option<usize> {
        self.effect_slots.iter().position(|slot| slot.id == id)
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
