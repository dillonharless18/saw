use std::sync::{Mutex, MutexGuard};

use saw_core::Session;
use saw_engine::{AudioPool, EngineHandle};

use crate::for_the_engine::ForTheEngine;
use crate::helper_starts::AfterHandOver;
use crate::plugin_helpers::{PluginHelpers, edits_into};
use crate::{AppState, helper_starts, lock, session_taken_now, sequence_of};

pub(crate) struct Playback<'a> {
    pub(crate) session: &'a Mutex<Session>,
    pub(crate) audio: &'a Mutex<AudioPool>,
    pub(crate) plugins: &'a Mutex<PluginHelpers>,
    pub(crate) engine: &'a Mutex<EngineHandle>,
    pub(crate) in_edit_order: &'a Mutex<()>,
    pub(crate) sample_rate: u32,
}

impl AppState {
    pub(crate) fn playback(&self) -> Playback<'_> {
        Playback { session: &self.session, audio: &self.audio, plugins: &self.plugins, engine: &self.engine, in_edit_order: &self.in_edit_order, sample_rate: self.sample_rate }
    }
}

impl<'a> Playback<'a> {
    pub(crate) fn published<R, S, P>(&self, edit: impl FnOnce(&mut Session) -> R, seen: impl FnOnce(R, &Session) -> S, publish: impl FnOnce(S) -> P) -> Result<P, String> {
        let mut session = session_taken_now(self.session)?;
        let edited = edit(&mut session);
        let session = self.played(session)?;
        let seen = seen(edited, &session);
        let in_edit_order = lock(self.in_edit_order, "edit order")?;
        drop(session);
        let published = publish(seen);
        drop(in_edit_order);
        Ok(published)
    }

    pub(crate) fn played(&self, session: MutexGuard<'a, Session>) -> Result<MutexGuard<'a, Session>, String> {
        let starts = self.planned(&session)?;
        if starts.is_empty() {
            return Ok(session);
        }
        drop(session);
        self.handed_over(starts.started())
    }

    pub(crate) fn handed_over(&self, mut started: helper_starts::Started) -> Result<MutexGuard<'a, Session>, String> {
        loop {
            let mut session = session_taken_now(self.session)?;
            let handed = self.loaded(&session, |plugins, engine| plugins.handed_over(session.project(), started, engine))?;
            let turned = edits_into(&mut session, handed.edits);
            if handed.after == AfterHandOver::Done && !turned {
                return Ok(session);
            }
            let starts = self.planned(&session)?;
            if starts.is_empty() {
                return Ok(session);
            }
            drop(session);
            started = starts.started();
        }
    }

    fn planned(&self, session: &Session) -> Result<helper_starts::Starts, String> {
        self.loaded(session, |plugins, engine| plugins.planned(session.project(), engine))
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
