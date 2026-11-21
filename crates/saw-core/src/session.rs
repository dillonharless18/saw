//! A working session: the project, its undo history and the one pending
//! proposal. Everything that changes the music goes through here, which is
//! what lets a proposal stay an overlay until it is accepted.

use std::fmt;

use crate::notation::bars;
use crate::{Command, CommandError, History, Note, NoteRef, NotesError, Project, RegionError, TrackId};

/// An edit an AI has proposed and nobody has accepted yet: replace the notes
/// on `track` that start in `[start_tick, end_tick)` with `added`.
#[derive(Debug, Clone, PartialEq)]
pub struct Proposal {
    /// Distinct for every proposal in a session.
    pub id: u32,
    pub track: TrackId,
    pub start_tick: u64,
    pub end_tick: u64,
    /// The notes it would take away.
    pub removed: Vec<NoteRef>,
    /// The notes it would put in, at absolute start ticks.
    pub added: Vec<Note>,
}

impl Proposal {
    /// The edit as commands: one batch, so one undo step.
    fn commands(&self) -> Vec<Command> {
        let mut commands = Vec::new();
        if !self.removed.is_empty() {
            commands.push(Command::DeleteNotes {
                notes: self.removed.clone(),
            });
        }
        commands.extend(self.added.iter().map(|n| Command::AddNote {
            track: self.track,
            pitch: n.pitch,
            start_tick: n.start_tick,
            duration_ticks: n.duration_ticks,
            velocity: n.velocity,
        }));
        commands
    }
}

/// A request to write notes: replace the notes on the track named `track`
/// that start in bars `start_bar..=end_bar` with those in `notes` (text, one
/// per line, as `read_region` lists them).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotesWrite<'a> {
    pub track: &'a str,
    pub start_bar: u32,
    pub end_bar: u32,
    pub notes: &'a str,
}

/// Which side of an open proposal is being heard: the A/B of auditioning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hearing {
    /// A: the project as it is.
    Original,
    /// B: the project as it would be if the proposal were accepted.
    Proposal,
}

/// Why notes could not be written as a proposal. Messages are written for
/// the model, so it can correct the call and try again.
#[derive(Debug, Clone, PartialEq)]
pub enum WriteError {
    UnknownTrack { name: String, known: Vec<String> },
    Region(RegionError),
    Notes(NotesError),
    /// Notes (as positions) that start outside the bars being replaced.
    OutsideBars { positions: Vec<String>, bars: String },
    /// The project would refuse the note at `position`.
    Refused { position: String, reason: CommandError },
    /// No notes were given and none start in those bars: there is nothing to propose.
    NothingToChange { bars: String },
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WriteError::UnknownTrack { name, known } => write!(
                f,
                "there is no track named \"{name}\". Tracks: {}.",
                known.iter().map(|k| format!("\"{k}\"")).collect::<Vec<_>>().join(", ")
            ),
            WriteError::Region(e) => write!(f, "{e}"),
            WriteError::Notes(e) => write!(f, "{e}"),
            WriteError::OutsideBars { positions, bars } => write!(
                f,
                "nothing was written: every note must start in {bars}, the bars being replaced, \
                 but these do not: {}. Widen the range or move the notes.",
                positions.join(", ")
            ),
            WriteError::Refused { position, reason } => write!(
                f,
                "nothing was written: the note at {position} cannot be placed ({reason}). \
                 Notes can only go where the track has a clip."
            ),
            WriteError::NothingToChange { bars } => write!(
                f,
                "nothing was written: no notes were given and no notes start in {bars}, so there is nothing to change."
            ),
        }
    }
}

impl std::error::Error for WriteError {}

#[derive(Debug)]
pub struct Session {
    project: Project,
    history: History,
    proposal: Option<Proposal>,
    /// The side being heard while `proposal` is open; `Original` otherwise.
    hearing: Hearing,
    next_proposal_id: u32,
}

impl Session {
    pub fn new(project: Project) -> Self {
        Self {
            project,
            history: History::new(),
            proposal: None,
            hearing: Hearing::Original,
            next_proposal_id: 1,
        }
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    /// The proposal waiting to be accepted or rejected, if any.
    pub fn proposal(&self) -> Option<&Proposal> {
        self.proposal.as_ref()
    }

    /// Which side is being heard. Always the original with no proposal open.
    pub fn hearing(&self) -> Hearing {
        self.hearing
    }

    /// Choose which side to hear, and return the side now heard. Changes
    /// neither the project nor the undo history. With no proposal open there
    /// is only the original, whatever is asked for.
    pub fn hear(&mut self, side: Hearing) -> Hearing {
        if self.proposal.is_some() {
            self.hearing = side;
        }
        self.hearing
    }

    /// Flip between hearing the original and the proposal, and return the
    /// side now heard. Like `hear`, it changes nothing else.
    pub fn toggle_hearing(&mut self) -> Hearing {
        self.hear(match self.hearing {
            Hearing::Original => Hearing::Proposal,
            Hearing::Proposal => Hearing::Original,
        })
    }

    /// What should sound: the project, or, while the proposal is being
    /// heard, the project as the proposal would leave it. The engine plays
    /// this, so an audition goes through the same path as everything else.
    pub fn audible(&self) -> Project {
        let mut audible = self.project.clone();
        if let (Hearing::Proposal, Some(proposal)) = (self.hearing, &self.proposal) {
            for command in proposal.commands() {
                // Checked when the proposal was written; if the project has
                // somehow moved on, the original is the honest thing to play.
                if audible.apply(command).is_err() {
                    return self.project.clone();
                }
            }
        }
        audible
    }

    /// Drop the open proposal, and with it the audition.
    fn close_proposal(&mut self) -> Option<Proposal> {
        self.hearing = Hearing::Original;
        self.proposal.take()
    }

    /// Apply a hand edit as one undo step. An open proposal is rejected
    /// first: it was written against the music as it was.
    pub fn edit(&mut self, commands: Vec<Command>) -> Result<Vec<NoteRef>, CommandError> {
        self.close_proposal();
        self.history.apply(&mut self.project, commands)
    }

    /// Undo the latest step, rejecting an open proposal first.
    pub fn undo(&mut self) -> Result<Option<Vec<NoteRef>>, CommandError> {
        self.close_proposal();
        self.history.undo(&mut self.project)
    }

    /// Redo the step undone last, rejecting an open proposal first.
    pub fn redo(&mut self) -> Result<Option<Vec<NoteRef>>, CommandError> {
        self.close_proposal();
        self.history.redo(&mut self.project)
    }

    /// Propose what `write` asks for. The project is not changed. The new
    /// proposal takes the place of an open one and is the side heard; a write that fails leaves
    /// everything, an open proposal included, as it was.
    pub fn write_notes(&mut self, write: NotesWrite) -> Result<&Proposal, WriteError> {
        let NotesWrite {
            track,
            start_bar,
            end_bar,
            notes: text,
        } = write;
        let tracks = self.project.tracks();
        let track = tracks
            .iter()
            .find(|t| t.name == track)
            .map(|t| t.id)
            .ok_or_else(|| WriteError::UnknownTrack {
                name: track.to_string(),
                known: tracks.iter().map(|t| t.name.clone()).collect(),
            })?;
        let (start_tick, end_tick) = self.project.bar_range(start_bar, end_bar).map_err(WriteError::Region)?;
        let added = self.project.parse_notes(text).map_err(WriteError::Notes)?;

        let in_bars = |tick: u64| (start_tick..end_tick).contains(&tick);
        let outside: Vec<String> = added
            .iter()
            .filter(|n| !in_bars(n.start_tick))
            .map(|n| self.project.position_at(n.start_tick).to_string())
            .collect();
        let bars = bars(start_bar, end_bar);
        if !outside.is_empty() {
            return Err(WriteError::OutsideBars { positions: outside, bars });
        }

        let removed: Vec<NoteRef> = self
            .project
            .timeline_notes()
            .iter()
            .filter(|n| n.track == track && in_bars(n.start_tick))
            .map(|n| n.id)
            .collect();
        if removed.is_empty() && added.is_empty() {
            return Err(WriteError::NothingToChange { bars });
        }
        let proposal = Proposal {
            id: self.next_proposal_id,
            track,
            start_tick,
            end_tick,
            removed,
            added,
        };

        // Try it on a copy, so accepting can't fail on a note the project refuses.
        let mut trial = self.project.clone();
        for command in proposal.commands() {
            let position = match &command {
                Command::AddNote { start_tick, .. } => self.project.position_at(*start_tick).to_string(),
                _ => String::new(),
            };
            trial
                .apply(command)
                .map_err(|reason| WriteError::Refused { position, reason })?;
        }

        self.next_proposal_id += 1;
        // A new proposal is heard straight away: it is what was asked for.
        self.hearing = Hearing::Proposal;
        Ok(self.proposal.insert(proposal))
    }

    /// Apply the open proposal as one undo step and return the notes it
    /// added. `None`, and nothing changes, unless the open proposal is the
    /// one with this `id`: the caller accepts what it was shown, not whatever
    /// has replaced it since.
    pub fn accept(&mut self, id: u32) -> Result<Option<Vec<NoteRef>>, CommandError> {
        if self.proposal.as_ref().map(|p| p.id) != Some(id) {
            return Ok(None);
        }
        let Some(proposal) = self.close_proposal() else {
            return Ok(None);
        };
        self.history.apply(&mut self.project, proposal.commands()).map(Some)
    }

    /// Drop the open proposal. Returns whether there was one.
    pub fn reject(&mut self) -> bool {
        self.close_proposal().is_some()
    }
}
