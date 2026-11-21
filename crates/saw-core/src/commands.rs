//! The command API: every edit to the project, by hand or by the AI, is a
//! `Command` applied here. A command that fails leaves the project unchanged.

use std::fmt;

use crate::{ClipContent, ClipPlacement, Note, NoteRef, Project, TrackId};

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Add a note at an absolute `start_tick`, into the clip placed on `track` there.
    AddNote {
        track: TrackId,
        pitch: u8,
        start_tick: u64,
        duration_ticks: u64,
        velocity: u8,
    },
    /// Shift notes by the same amount in time and pitch.
    MoveNotes {
        notes: Vec<NoteRef>,
        delta_ticks: i64,
        delta_pitch: i32,
    },
    /// Lengthen (or, with a negative delta, shorten) notes by the same amount.
    ResizeNotes {
        notes: Vec<NoteRef>,
        delta_ticks: i64,
    },
    DeleteNotes {
        notes: Vec<NoteRef>,
    },
    /// Put deleted notes back under their original references: the inverse
    /// of `DeleteNotes`, which is how undo keeps a note's identity.
    RestoreNotes {
        notes: Vec<(NoteRef, Note)>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandError {
    /// No clip is placed on the track at that tick.
    NoClipAt { track: TrackId, tick: u64 },
    /// The note doesn't exist (any more).
    UnknownNote(NoteRef),
    /// A note to restore is already there.
    NoteExists(NoteRef),
    /// The note would start outside its clip, or have a pitch or velocity
    /// outside MIDI's 0–127. `None` is a note being added.
    OutOfRange(Option<NoteRef>),
    /// The note would be shorter than one tick. `None` is a note being added.
    TooShort(Option<NoteRef>),
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CommandError::NoClipAt { track, tick } => {
                write!(f, "no clip on track {} at tick {tick}", track.0)
            }
            CommandError::UnknownNote(r) => {
                write!(f, "no note {} in clip {}", r.note.0, r.clip.0)
            }
            CommandError::NoteExists(r) => {
                write!(f, "note {} already exists in clip {}", r.note.0, r.clip.0)
            }
            CommandError::OutOfRange(r) => write!(
                f,
                "{} would start outside its clip or leave MIDI's 0–127 pitch/velocity range",
                describe(r)
            ),
            CommandError::TooShort(r) => {
                write!(f, "{} would be shorter than one tick", describe(r))
            }
        }
    }
}

impl std::error::Error for CommandError {}

fn describe(r: &Option<NoteRef>) -> String {
    match r {
        Some(r) => format!("note {} in clip {}", r.note.0, r.clip.0),
        None => "the new note".to_string(),
    }
}

/// The highest MIDI pitch and velocity.
const MIDI_MAX: u8 = 127;

/// The rules every note in a clip `clip_length` ticks long must keep. Every
/// command that creates or changes a note goes through here. `r` names the
/// note in the error (`None` for a note being added).
fn check(note: Note, clip_length: u64, r: Option<NoteRef>) -> Result<Note, CommandError> {
    if note.start_tick >= clip_length || note.pitch > MIDI_MAX || note.velocity > MIDI_MAX {
        return Err(CommandError::OutOfRange(r));
    }
    if note.duration_ticks < 1 {
        return Err(CommandError::TooShort(r));
    }
    Ok(note)
}

impl Project {
    /// Apply one command. Returns the notes it created or changed.
    pub fn apply(&mut self, command: Command) -> Result<Vec<NoteRef>, CommandError> {
        self.apply_invertibly(command).map(|(touched, _)| touched)
    }

    /// Apply one command. Returns the notes it created or changed, and the
    /// command that undoes it exactly.
    pub(crate) fn apply_invertibly(&mut self, command: Command) -> Result<(Vec<NoteRef>, Command), CommandError> {
        match command {
            Command::AddNote {
                track,
                pitch,
                start_tick,
                duration_ticks,
                velocity,
            } => {
                let placement = self.placement_at(track, start_tick).ok_or(CommandError::NoClipAt {
                    track,
                    tick: start_tick,
                })?;
                let clip = self.clip_mut(placement.clip).expect("placement found its clip");
                let note = Note::new(pitch, start_tick - placement.start_tick, duration_ticks, velocity);
                let id = clip.insert_note(check(note, clip.length_ticks, None)?);
                let added = vec![NoteRef {
                    clip: placement.clip,
                    note: id,
                }];
                Ok((added.clone(), Command::DeleteNotes { notes: added }))
            }
            Command::MoveNotes {
                notes,
                delta_ticks,
                delta_pitch,
            } => {
                let inverse = Command::MoveNotes {
                    notes: notes.clone(),
                    delta_ticks: delta_ticks.wrapping_neg(),
                    delta_pitch: delta_pitch.wrapping_neg(),
                };
                let moved = self.edit_notes(notes, |r, n| {
                    let start_tick = n.start_tick.checked_add_signed(delta_ticks);
                let pitch = (n.pitch as i32).checked_add(delta_pitch).and_then(|p| u8::try_from(p).ok());
                    match (start_tick, pitch) {
                        (Some(start_tick), Some(pitch)) => Ok(Note {
                            start_tick,
                            pitch,
                            ..n
                        }),
                        _ => Err(CommandError::OutOfRange(Some(r))),
                    }
                })?;
                Ok((moved, inverse))
            }
            Command::ResizeNotes { notes, delta_ticks } => {
                let inverse = Command::ResizeNotes {
                    notes: notes.clone(),
                    delta_ticks: delta_ticks.wrapping_neg(),
                };
                let resized = self.edit_notes(notes, |r, n| {
                    let duration_ticks = n
                        .duration_ticks
                        .checked_add_signed(delta_ticks)
                        .ok_or(CommandError::TooShort(Some(r)))?;
                    Ok(Note { duration_ticks, ..n })
                })?;
                Ok((resized, inverse))
            }
            Command::DeleteNotes { notes } => {
                let mut deleted: Vec<(NoteRef, Note)> = Vec::with_capacity(notes.len());
                for r in notes {
                    let note = self.note(r).ok_or(CommandError::UnknownNote(r))?;
                    if !deleted.iter().any(|(d, _)| *d == r) {
                        deleted.push((r, note));
                    }
                }
                for (r, _) in &deleted {
                    self.clip_mut(r.clip).expect("checked above").remove_note(r.note);
                }
                Ok((Vec::new(), Command::RestoreNotes { notes: deleted }))
            }
            Command::RestoreNotes { notes } => {
                for (i, (r, note)) in notes.iter().enumerate() {
                    let clip = self.clip(r.clip).ok_or(CommandError::UnknownNote(*r))?;
                    let repeated = notes[..i].iter().any(|(earlier, _)| earlier == r);
                    if repeated || self.note(*r).is_some() {
                        return Err(CommandError::NoteExists(*r));
                    }
                    check(*note, clip.length_ticks, Some(*r))?;
                }
                let restored: Vec<NoteRef> = notes.iter().map(|(r, _)| *r).collect();
                for (r, note) in notes {
                    self.clip_mut(r.clip).expect("checked above").restore_note(r.note, note);
                }
                Ok((restored.clone(), Command::DeleteNotes { notes: restored }))
            }
        }
    }

    /// The clip placement on `track` that covers absolute `tick`, if any.
    fn placement_at(&self, track: TrackId, tick: u64) -> Option<ClipPlacement> {
        let track = self.tracks.iter().find(|t| t.id == track)?;
        track
            .placements
            .iter()
            .find(|pl| {
                self.clip(pl.clip)
                    .is_some_and(|c| (pl.start_tick..pl.start_tick + c.length_ticks).contains(&tick))
            })
            .copied()
    }

    /// Replace each referenced note with `edit(note)`, which must still keep
    /// the note rules. Every edit is checked before any is written, so one
    /// failure leaves the project unchanged.
    fn edit_notes(
        &mut self,
        refs: Vec<NoteRef>,
        edit: impl Fn(NoteRef, Note) -> Result<Note, CommandError>,
    ) -> Result<Vec<NoteRef>, CommandError> {
        let mut edited = Vec::with_capacity(refs.len());
        for r in &refs {
            let note = self.note(*r).ok_or(CommandError::UnknownNote(*r))?;
            let clip_length = self.clip(r.clip).expect("the note's clip exists").length_ticks;
            edited.push((*r, check(edit(*r, note)?, clip_length, Some(*r))?));
        }
        for (r, note) in edited {
            *self.note_mut(r).expect("checked above") = note;
        }
        Ok(refs)
    }

    pub(crate) fn has_note(&self, r: NoteRef) -> bool {
        self.note(r).is_some()
    }

    fn note(&self, r: NoteRef) -> Option<Note> {
        let ClipContent::Midi { notes } = &self.clip(r.clip)?.content;
        notes.iter().find(|(id, _)| *id == r.note).map(|(_, n)| *n)
    }

    fn note_mut(&mut self, r: NoteRef) -> Option<&mut Note> {
        let ClipContent::Midi { notes } = &mut self.clip_mut(r.clip)?.content;
        notes.iter_mut().find(|(id, _)| *id == r.note).map(|(_, n)| n)
    }
}
