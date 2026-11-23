//! Transforms: changing notes that exist (their pitch, their place on the
//! grid, how hard they are played) without writing them out again. Worked
//! out here as a variation, which the session proposes like any other.

use std::fmt;

use crate::notation::{bars, pitch_name};
use crate::{CommandError, MIDI_MAX, Note, NoteRef, Project, RegionError, Sound, TimelineNote, TrackId, Variation};

/// The notes a transform is to act on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransformTarget<'a> {
    /// These notes (a selection).
    Notes(&'a [NoteRef]),
    /// The notes on the track named `track` that start in bars `start_bar..=end_bar`.
    Bars { track: &'a str, start_bar: u32, end_bar: u32 },
}

/// What to do to each of the notes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transform {
    /// Move the pitch up (or, negative, down) by this many semitones.
    Transpose { semitones: i32 },
    /// Move the start to the nearest multiple of `step_ticks`, as `Command::QuantiseNotes` does.
    Quantise { step_ticks: u64 },
    /// Play every note this hard, `MIN_VELOCITY` to 127.
    SetVelocity { velocity: u8 },
    /// Play every note this many percent as hard as now, each kept within `MIN_VELOCITY` to 127.
    ScaleVelocity { percent: u32 },
}

/// The quietest a transform makes a note: one at 0 would not sound.
const MIN_VELOCITY: u8 = 1;

impl Transform {
    /// Whether this is a transform at all, whatever notes it is given.
    fn checked(self) -> Result<(), TransformError> {
        match self {
            Transform::Quantise { step_ticks: 0 } => Err(TransformError::NoStep),
            Transform::SetVelocity { velocity } if !(MIN_VELOCITY..=MIDI_MAX).contains(&velocity) => {
                Err(TransformError::BadVelocity { velocity })
            }
            Transform::ScaleVelocity { percent: 0 } => Err(TransformError::BadPercent),
            _ => Ok(()),
        }
    }
}

/// Why notes could not be transformed. Messages are written for the model,
/// so it can correct the call and try again.
#[derive(Debug, Clone, PartialEq)]
pub enum TransformError {
    /// There are no notes to act on: none were given, or none start in those bars.
    NoNotes,
    /// A note that was given is not in the project (any more).
    NotThere,
    /// The notes are on more than one track; a proposal changes one.
    SeveralTracks,
    UnknownTrack { name: String, known: Vec<String> },
    Region(RegionError),
    /// The bars reach beyond the end of the project.
    BeyondProject { bars: String, length_bars: u32 },
    /// Transposing would take the note `note` at `position` off the top (`above`) or the bottom.
    OutOfRange { note: String, position: String, above: bool },
    /// The notes are a drum track's: a hit is a pad, not a pitch, and is not transposed.
    DrumTrack,
    /// Notes were to be quantised to a step of no length.
    NoStep,
    BadVelocity { velocity: u8 },
    BadPercent,
    /// Every note is already as the transform would leave it.
    NothingToChange,
    /// The project would refuse the note at `position`.
    Refused { position: String, reason: CommandError },
}

impl fmt::Display for TransformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "nothing was proposed: ")?;
        match self {
            TransformError::NoNotes => write!(f, "there are no notes there to change"),
            TransformError::NotThere => write!(
                f,
                "one of those notes is no longer in the project. Read the bars again and name them by track and bars."
            ),
            TransformError::SeveralTracks => write!(f, "those notes are on more than one track; change one track at a time"),
            TransformError::UnknownTrack { name, known } => write!(
                f,
                "there is no track named \"{name}\". Tracks: {}.",
                known.iter().map(|k| format!("\"{k}\"")).collect::<Vec<_>>().join(", ")
            ),
            TransformError::Region(e) => write!(f, "{e}"),
            TransformError::BeyondProject { bars, length_bars } => write!(
                f,
                "{bars} reaches beyond the end of the project, which is {length_bars} bar{} long",
                if *length_bars == 1 { "" } else { "s" }
            ),
            TransformError::OutOfRange { note, position, above } => write!(
                f,
                "that would take {note} at {position} {} there is ({}). Transpose by less, or leave that note out.",
                if *above { "above the highest note" } else { "below the lowest note" },
                if *above { pitch_name(MIDI_MAX) } else { pitch_name(0) },
            ),
            TransformError::DrumTrack => write!(
                f,
                "those are hits on a drum track, and a hit is not transposed: each is a pad, not a pitch. \
                 To change which pads are hit, write the bars again."
            ),
            TransformError::NoStep => write!(f, "the step to quantise to has no length"),
            TransformError::BadVelocity { velocity } => {
                write!(f, "a velocity is {MIN_VELOCITY} to {MIDI_MAX} (got {velocity})")
            }
            TransformError::BadPercent => write!(f, "the percent to scale velocities by must be above 0 (100 leaves them as they are)"),
            TransformError::NothingToChange => {
                write!(f, "nothing would change: the notes are already as that would leave them")
            }
            TransformError::Refused { position, reason } => write!(f, "the note at {position} was refused: {reason}"),
        }
    }
}

impl std::error::Error for TransformError {}

impl Project {
    /// What `transform` would do to `target`, as a variation: every note
    /// asked for goes and its transformed self comes, the ones it happens to
    /// leave as they are included. So what is proposed, and what accepting
    /// hands back to be selected, is the whole of what was asked about, and
    /// a further request about "these notes" still means all of them. Notes
    /// that were not asked for take no part.
    pub(crate) fn transformed(&self, target: TransformTarget, transform: Transform) -> Result<Variation, TransformError> {
        // First what is wrong with the request itself, whatever notes there are.
        transform.checked()?;
        let notes = self.targeted(target)?;
        let track = notes[0].track;
        if notes.iter().any(|n| n.track != track) {
            return Err(TransformError::SeveralTracks);
        }
        let mut added = Vec::with_capacity(notes.len());
        let mut changes = false;
        for note in &notes {
            let (pitch, start_tick, velocity) = self.transform_one(note, transform)?;
            changes |= (pitch, start_tick, velocity) != (note.pitch, note.start_tick, note.velocity);
            added.push(Note::new(pitch, start_tick, note.duration_ticks, velocity));
        }
        if !changes {
            return Err(TransformError::NothingToChange);
        }
        let removed: Vec<NoteRef> = notes.iter().map(|n| n.id).collect();
        // The bars the change is in: from the first to the last of the notes, before or after.
        let bar = self.time_signature().ticks_per_bar();
        let starts = || notes.iter().map(|n| n.start_tick).chain(added.iter().map(|n| n.start_tick));
        let first = starts().min().expect("there is at least one note");
        let last = starts().max().expect("there is at least one note");
        Ok(Variation {
            // A transform stands alone: nothing joins it.
            label: String::new(),
            track,
            start_tick: first - first % bar,
            end_tick: last - last % bar + bar,
            removed,
            added,
        })
    }

    /// The notes `target` names, as they are on the timeline. Never empty,
    /// and each note once: one in a clip that plays in several places is
    /// one note, taken where it is first heard among those named.
    fn targeted(&self, target: TransformTarget) -> Result<Vec<TimelineNote>, TransformError> {
        let on_timeline = self.timeline_notes();
        let mut notes: Vec<TimelineNote> = match target {
            TransformTarget::Notes(refs) => {
                if refs.iter().any(|r| !on_timeline.iter().any(|n| n.id == *r)) {
                    return Err(TransformError::NotThere);
                }
                on_timeline.into_iter().filter(|n| refs.contains(&n.id)).collect()
            }
            TransformTarget::Bars { track, start_bar, end_bar } => {
                let track = self.track_named(track)?;
                let (start_tick, end_tick) = self.bar_range(start_bar, end_bar).map_err(TransformError::Region)?;
                if end_bar > self.length_bars() {
                    return Err(TransformError::BeyondProject {
                        bars: bars(start_bar, end_bar),
                        length_bars: self.length_bars(),
                    });
                }
                on_timeline
                    .into_iter()
                    .filter(|n| n.track == track && (start_tick..end_tick).contains(&n.start_tick))
                    .collect()
            }
        };
        let mut seen: Vec<NoteRef> = Vec::with_capacity(notes.len());
        notes.retain(|n| {
            let first = !seen.contains(&n.id);
            seen.push(n.id);
            first
        });
        if notes.is_empty() {
            return Err(TransformError::NoNotes);
        }
        Ok(notes)
    }

    fn track_named(&self, name: &str) -> Result<TrackId, TransformError> {
        self.tracks()
            .iter()
            .find(|t| t.name == name)
            .map(|t| t.id)
            .ok_or_else(|| TransformError::UnknownTrack {
                name: name.to_string(),
                known: self.tracks().iter().map(|t| t.name.clone()).collect(),
            })
    }

    /// The pitch, start (on the timeline) and velocity `note` has after `transform`.
    fn transform_one(&self, note: &TimelineNote, transform: Transform) -> Result<(u8, u64, u8), TransformError> {
        let unchanged = (note.pitch, note.start_tick, note.velocity);
        Ok(match transform {
            Transform::Transpose { .. } if note.sound == Sound::DrumKit => return Err(TransformError::DrumTrack),
            Transform::Transpose { semitones } => {
                let pitch = i64::from(note.pitch) + i64::from(semitones);
                let pitch = u8::try_from(pitch).ok().filter(|p| *p <= MIDI_MAX).ok_or_else(|| TransformError::OutOfRange {
                    note: pitch_name(note.pitch),
                    position: self.position_at(note.start_tick).to_string(),
                    above: semitones > 0,
                })?;
                (pitch, unchanged.1, unchanged.2)
            }
            Transform::Quantise { step_ticks } => {
                // The shift, not the place: this may be a later hearing of a note whose clip plays more than once.
                let shift = self.quantise_shift(note.id, step_ticks).ok_or(TransformError::NotThere)?;
                let start_tick = note.start_tick.checked_add_signed(shift).ok_or(TransformError::NotThere)?;
                (unchanged.0, start_tick, unchanged.2)
            }
            Transform::SetVelocity { velocity } => (unchanged.0, unchanged.1, velocity),
            // A silent note (velocity 0, from a file) has nothing to scale, and is not made to sound.
            Transform::ScaleVelocity { .. } if note.velocity == 0 => unchanged,
            Transform::ScaleVelocity { percent } => {
                // Rounded to the nearest, halves upward; held within what a sounding note can have.
                let scaled = (u64::from(note.velocity) * u64::from(percent) + 50) / 100;
                let velocity = scaled.clamp(u64::from(MIN_VELOCITY), u64::from(MIDI_MAX)) as u8;
                (unchanged.0, unchanged.1, velocity)
            }
        })
    }
}
