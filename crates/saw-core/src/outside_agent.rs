use crate::proposer::{LastProposal, Proposer};
use crate::{
    BarsCopied, BarsCopy, ClipChange, ClipChangeError, CopyError, MixChange, MixError, NotesWrite, ProjectSettings, Proposal, Session, SettingsChange,
    SettingsError, TrackChange, TrackChangeError, Transform, TransformError, TransformTarget, WriteError,
};

#[derive(Debug, Clone, PartialEq)]
pub struct AppChange {
    pub by: Proposer,
    pub step: Option<u64>,
    pub changes: Vec<String>,
    pub proposal_set_aside: Option<u32>,
}

impl AppChange {
    fn stepped(by: &Proposer, made: &SettingsChange) -> Self {
        AppChange { by: by.clone(), step: Some(made.step), changes: made.changes.clone(), proposal_set_aside: made.proposal_set_aside }
    }

    fn outside_undo(by: &Proposer, changes: &[String]) -> Self {
        AppChange { by: by.clone(), step: None, changes: changes.to_vec(), proposal_set_aside: None }
    }
}

pub struct OutsideAgent<'s> {
    session: &'s mut Session,
    by: Proposer,
}

impl Session {
    pub fn outside_agent(&mut self, app: &str) -> OutsideAgent<'_> {
        OutsideAgent { session: self, by: Proposer::App(app.to_string()) }
    }
}

impl OutsideAgent<'_> {
    pub fn write_notes(&mut self, write: NotesWrite) -> Result<&Proposal, WriteError> {
        let into = self.session.joinable_by(&self.by);
        self.session.write_notes_by(NotesWrite { into, ..write }, &self.by)
    }

    pub fn copy_bars(&mut self, copy: BarsCopy) -> Result<BarsCopied, CopyError> {
        let into = self.session.joinable_by(&self.by);
        self.session.copy_bars_by(BarsCopy { into, ..copy }, &self.by)
    }

    pub fn transform_notes(&mut self, target: TransformTarget, transform: Transform, summary: &str) -> Result<&Proposal, TransformError> {
        self.session.transform_notes_joining_by(target, transform, summary, &self.by)
    }

    pub fn finish_proposal(&mut self) -> Option<u32> {
        self.session.finish_proposal_of(&self.by)
    }

    pub fn set_project(&mut self, settings: ProjectSettings) -> Result<SettingsChange, SettingsError> {
        let made = self.session.set_project(settings)?;
        self.session.record_app_change(AppChange::stepped(&self.by, &made));
        Ok(made)
    }

    pub fn change_track(&mut self, change: TrackChange) -> Result<SettingsChange, TrackChangeError> {
        let made = self.session.change_track(change)?;
        self.session.record_app_change(AppChange::stepped(&self.by, &made));
        Ok(made)
    }

    pub fn change_clip(&mut self, change: ClipChange) -> Result<SettingsChange, ClipChangeError> {
        let made = self.session.change_clip(change)?;
        self.session.record_app_change(AppChange::stepped(&self.by, &made));
        Ok(made)
    }

    pub fn mix_track(&mut self, change: MixChange) -> Result<Vec<String>, MixError> {
        let done = self.session.mix_track(change)?;
        self.session.record_app_change(AppChange::outside_undo(&self.by, &done));
        Ok(done)
    }

    pub fn last_proposal(&self) -> Option<&LastProposal> {
        self.session.last_proposal_of(&self.by)
    }
}
