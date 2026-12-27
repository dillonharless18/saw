use crate::proposer::{LastProposal, Proposer};
use crate::{NotesTransformed, 
    BarsCopied, BarsCopy, ClipChange, ClipChangeError, ControlsChanged, ControlsAsked, CopyError, MixChange, MixError, NotesWrite, ProjectSettings, Proposal, Session, SettingsChange,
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

    fn mix_change(by: &Proposer, changes: &[String], step: Option<u64>) -> Self {
        AppChange { by: by.clone(), step, changes: changes.to_vec(), proposal_set_aside: None }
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

    pub fn transform_notes(&mut self, target: TransformTarget, transforms: &[Transform], summary: &str) -> Result<&Proposal, TransformError> {
        self.session.transform_notes_joining_by(NotesTransformed { target, transforms, summary, into: None }, &self.by)
    }

    pub fn finish_proposal(&mut self) -> Option<u32> {
        self.session.finish_proposal_of(&self.by)
    }

    fn recorded(&mut self, made: SettingsChange) -> SettingsChange {
        self.session.record_app_change(AppChange::stepped(&self.by, &made));
        made
    }

    pub fn set_project(&mut self, settings: ProjectSettings) -> Result<SettingsChange, SettingsError> {
        self.session.set_project(settings).map(|made| self.recorded(made))
    }

    pub fn change_track(&mut self, change: TrackChange) -> Result<SettingsChange, TrackChangeError> {
        self.session.change_track(change).map(|made| self.recorded(made))
    }

    pub fn take_controls_set(&mut self, asked: &ControlsAsked, changed: Result<ControlsChanged, String>) -> Result<SettingsChange, TrackChangeError> {
        self.session.take_controls_set(asked, changed).map(|made| self.recorded(made))
    }

    pub fn change_clip(&mut self, change: ClipChange) -> Result<SettingsChange, ClipChangeError> {
        self.session.change_clip(change).map(|made| self.recorded(made))
    }

    pub fn mix_track(&mut self, change: MixChange) -> Result<Vec<String>, MixError> {
        let done = self.session.mix_track_stepped(change)?;
        self.session.record_app_change(AppChange::mix_change(&self.by, &done.changes, done.step));
        Ok(done.changes)
    }

    pub fn mix_changes_are_undo_steps(&self) -> bool {
        self.session.mix_changes_are_undo_steps()
    }

    pub fn last_proposal(&self) -> Option<&LastProposal> {
        self.session.last_proposal_of(&self.by)
    }
}
