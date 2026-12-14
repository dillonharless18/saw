use saw_core::TrackId;
use saw_engine::{Effect, EngineHandle, Instrument};

pub trait PlaysPlugins {
    fn play_through(&mut self, track: TrackId, instrument: Box<dyn Instrument>);
    fn put_effects_on(&mut self, track: TrackId, effects: Vec<Box<dyn Effect>>);
    fn play_built_in(&mut self, track: TrackId);
}

impl PlaysPlugins for EngineHandle {
    fn play_through(&mut self, track: TrackId, instrument: Box<dyn Instrument>) {
        EngineHandle::play_through(self, track, instrument);
    }

    fn put_effects_on(&mut self, track: TrackId, effects: Vec<Box<dyn Effect>>) {
        EngineHandle::put_effects_on(self, track, effects);
    }

    fn play_built_in(&mut self, track: TrackId) {
        EngineHandle::play_built_in(self, track);
    }
}
