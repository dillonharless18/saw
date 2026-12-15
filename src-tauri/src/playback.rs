use std::sync::{Mutex, MutexGuard};

use saw_core::Session;
use saw_engine::{AudioPool, EngineHandle};

use crate::for_the_engine::ForTheEngine;
use crate::plugin_helpers::PluginHelpers;
use crate::{AppState, helper_starts, lock, sequence_of};

pub(crate) struct Playback<'a> {
    pub(crate) session: &'a Mutex<Session>,
    pub(crate) audio: &'a Mutex<AudioPool>,
    pub(crate) plugins: &'a Mutex<PluginHelpers>,
    pub(crate) engine: &'a Mutex<EngineHandle>,
    pub(crate) sample_rate: u32,
}

impl AppState {
    pub(crate) fn playback(&self) -> Playback<'_> {
        Playback { session: &self.session, audio: &self.audio, plugins: &self.plugins, engine: &self.engine, sample_rate: self.sample_rate }
    }
}

impl<'a> Playback<'a> {
    pub(crate) fn played(&self, session: MutexGuard<'a, Session>) -> Result<MutexGuard<'a, Session>, String> {
        let starts = self.loaded(&session, |plugins, engine| plugins.planned(session.project(), engine))?;
        if starts.is_empty() {
            return Ok(session);
        }
        drop(session);
        self.handed_over(starts.started())
    }

    pub(crate) fn handed_over(&self, started: helper_starts::Started) -> Result<MutexGuard<'a, Session>, String> {
        let session = lock(self.session, "session")?;
        self.loaded(&session, |plugins, engine| plugins.handed_over(session.project(), started, engine))?;
        Ok(session)
    }

    fn loaded<R>(&self, session: &Session, helpers: impl FnOnce(&mut PluginHelpers, &mut ForTheEngine) -> R) -> Result<R, String> {
        let audio = lock(self.audio, "audio")?.clone();
        let sequence = sequence_of(session, &audio, self.sample_rate);
        let mut plugins = lock(self.plugins, "plugins")?;
        let mut for_the_engine = ForTheEngine::default();
        let made = helpers(&mut plugins, &mut for_the_engine);
        let mut engine = lock(self.engine, "engine")?;
        for_the_engine.handed_to(&mut *engine);
        engine.load(sequence);
        Ok(made)
    }
}
