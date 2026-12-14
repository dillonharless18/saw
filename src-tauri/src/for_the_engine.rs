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

enum Handing {
    PlayThrough(TrackId, Box<dyn Instrument>),
    PutEffectsOn(TrackId, Vec<Box<dyn Effect>>),
    PlayBuiltIn(TrackId),
}

#[derive(Default)]
pub struct ForTheEngine(Vec<Handing>);

impl ForTheEngine {
    pub fn gathered(start: impl FnOnce(&mut ForTheEngine)) -> ForTheEngine {
        let mut gathered = ForTheEngine::default();
        start(&mut gathered);
        gathered
    }

    pub fn handed_to(self, engine: &mut impl PlaysPlugins) {
        for handing in self.0 {
            match handing {
                Handing::PlayThrough(track, instrument) => engine.play_through(track, instrument),
                Handing::PutEffectsOn(track, effects) => engine.put_effects_on(track, effects),
                Handing::PlayBuiltIn(track) => engine.play_built_in(track),
            }
        }
    }
}

impl PlaysPlugins for ForTheEngine {
    fn play_through(&mut self, track: TrackId, instrument: Box<dyn Instrument>) {
        self.0.push(Handing::PlayThrough(track, instrument));
    }

    fn put_effects_on(&mut self, track: TrackId, effects: Vec<Box<dyn Effect>>) {
        self.0.push(Handing::PutEffectsOn(track, effects));
    }

    fn play_built_in(&mut self, track: TrackId) {
        self.0.push(Handing::PlayBuiltIn(track));
    }
}
