use saw_core::{StripKey, TrackId};
use saw_engine::{BusId, Effect, EngineHandle, Instrument};

pub trait PlaysPlugins {
    fn play_through(&mut self, track: TrackId, instrument: Box<dyn Instrument>);
    fn put_switched_effects_on(&mut self, strip: StripKey, effects: Vec<Box<dyn Effect>>, on: Vec<bool>);
    fn switch_effect(&mut self, strip: StripKey, place: usize, on: bool);
    fn play_built_in(&mut self, track: TrackId);
}

impl PlaysPlugins for EngineHandle {
    fn play_through(&mut self, track: TrackId, instrument: Box<dyn Instrument>) {
        EngineHandle::play_through(self, track, instrument);
    }

    fn put_switched_effects_on(&mut self, strip: StripKey, effects: Vec<Box<dyn Effect>>, on: Vec<bool>) {
        match strip {
            StripKey::Track(track) => EngineHandle::put_switched_effects_on(self, track, effects, &on),
            StripKey::Bus(bus) => EngineHandle::put_switched_effects_on_bus(self, BusId(bus.0), effects, &on),
            StripKey::Master => EngineHandle::put_switched_effects_on_master(self, effects, &on),
        }
    }

    fn switch_effect(&mut self, strip: StripKey, place: usize, on: bool) {
        match strip {
            StripKey::Track(track) => EngineHandle::switch_effect(self, track, place, on),
            StripKey::Bus(bus) => EngineHandle::switch_bus_effect(self, BusId(bus.0), place, on),
            StripKey::Master => EngineHandle::switch_master_effect(self, place, on),
        }
    }

    fn play_built_in(&mut self, track: TrackId) {
        EngineHandle::play_built_in(self, track);
    }
}

enum Handing {
    PlayThrough(TrackId, Box<dyn Instrument>),
    PutEffectsOn(StripKey, Vec<Box<dyn Effect>>, Vec<bool>),
    SwitchEffect(StripKey, usize, bool),
    PlayBuiltIn(TrackId),
}

#[derive(Default)]
pub struct ForTheEngine(Vec<Handing>);

impl ForTheEngine {
    pub fn handed_to(self, engine: &mut impl PlaysPlugins) {
        for handing in self.0 {
            match handing {
                Handing::PlayThrough(track, instrument) => engine.play_through(track, instrument),
                Handing::PutEffectsOn(strip, effects, on) => engine.put_switched_effects_on(strip, effects, on),
                Handing::SwitchEffect(strip, place, on) => engine.switch_effect(strip, place, on),
                Handing::PlayBuiltIn(track) => engine.play_built_in(track),
            }
        }
    }
}

impl PlaysPlugins for ForTheEngine {
    fn play_through(&mut self, track: TrackId, instrument: Box<dyn Instrument>) {
        self.0.push(Handing::PlayThrough(track, instrument));
    }

    fn put_switched_effects_on(&mut self, strip: StripKey, effects: Vec<Box<dyn Effect>>, on: Vec<bool>) {
        self.0.push(Handing::PutEffectsOn(strip, effects, on));
    }

    fn switch_effect(&mut self, strip: StripKey, place: usize, on: bool) {
        self.0.push(Handing::SwitchEffect(strip, place, on));
    }

    fn play_built_in(&mut self, track: TrackId) {
        self.0.push(Handing::PlayBuiltIn(track));
    }
}
