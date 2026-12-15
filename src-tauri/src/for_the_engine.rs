use saw_core::TrackId;
use saw_engine::{Effect, EngineHandle, Instrument};

pub trait PlaysPlugins {
    fn play_through(&mut self, track: TrackId, instrument: Box<dyn Instrument>);
    fn put_switched_effects_on(&mut self, track: TrackId, effects: Vec<Box<dyn Effect>>, on: Vec<bool>);
    fn switch_effect(&mut self, track: TrackId, place: usize, on: bool);
    fn play_built_in(&mut self, track: TrackId);
}

impl PlaysPlugins for EngineHandle {
    fn play_through(&mut self, track: TrackId, instrument: Box<dyn Instrument>) {
        EngineHandle::play_through(self, track, instrument);
    }

    fn put_switched_effects_on(&mut self, track: TrackId, effects: Vec<Box<dyn Effect>>, on: Vec<bool>) {
        EngineHandle::put_switched_effects_on(self, track, effects, &on);
    }

    fn switch_effect(&mut self, track: TrackId, place: usize, on: bool) {
        EngineHandle::switch_effect(self, track, place, on);
    }

    fn play_built_in(&mut self, track: TrackId) {
        EngineHandle::play_built_in(self, track);
    }
}

enum Handing {
    PlayThrough(TrackId, Box<dyn Instrument>),
    PutEffectsOn(TrackId, Vec<Box<dyn Effect>>, Vec<bool>),
    SwitchEffect(TrackId, usize, bool),
    PlayBuiltIn(TrackId),
}

#[derive(Default)]
pub struct ForTheEngine(Vec<Handing>);

impl ForTheEngine {
    pub fn handed_to(self, engine: &mut impl PlaysPlugins) {
        for handing in self.0 {
            match handing {
                Handing::PlayThrough(track, instrument) => engine.play_through(track, instrument),
                Handing::PutEffectsOn(track, effects, on) => engine.put_switched_effects_on(track, effects, on),
                Handing::SwitchEffect(track, place, on) => engine.switch_effect(track, place, on),
                Handing::PlayBuiltIn(track) => engine.play_built_in(track),
            }
        }
    }
}

impl PlaysPlugins for ForTheEngine {
    fn play_through(&mut self, track: TrackId, instrument: Box<dyn Instrument>) {
        self.0.push(Handing::PlayThrough(track, instrument));
    }

    fn put_switched_effects_on(&mut self, track: TrackId, effects: Vec<Box<dyn Effect>>, on: Vec<bool>) {
        self.0.push(Handing::PutEffectsOn(track, effects, on));
    }

    fn switch_effect(&mut self, track: TrackId, place: usize, on: bool) {
        self.0.push(Handing::SwitchEffect(track, place, on));
    }

    fn play_built_in(&mut self, track: TrackId) {
        self.0.push(Handing::PlayBuiltIn(track));
    }
}
