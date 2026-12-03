use crate::proposer::{LastProposal, Proposer};
use crate::{BarsCopied, BarsCopy, CopyError, NotesWrite, Proposal, Session, Transform, TransformError, TransformTarget, WriteError};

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

    pub fn last_proposal(&self) -> Option<&LastProposal> {
        self.session.last_proposal_of(&self.by)
    }
}
