//! Transforms: changing notes that exist (their pitch, their place in
//! time, their length, how hard they are played) without writing them out again. Worked
//! out here as a variation, which the session proposes like any other.

use std::fmt;

use crate::notation::{bars, pitch_name};
use crate::{CommandError, MIDI_MAX, Note, NoteRef, Part, Project, RegionError, TimelineNote, TrackId, Variation};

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
    /// Move every start later (or, negative, earlier) by this many ticks. Lengths are kept.
    Move { ticks: i64 },
    /// Make every note this many ticks long, at least 1.
    SetLength { ticks: u64 },
    /// Make every note this many percent as long as now, to the nearest tick and never shorter than one.
    ScaleLength { percent: u32 },
    /// Make every note this many ticks longer (or, negative, shorter): what dragging a note's end does.
    ChangeLength { ticks: i64 },
}

impl Transform {
    /// Whether this changes only how long notes are.
    fn is_of_length(self) -> bool {
        matches!(self, Transform::SetLength { .. } | Transform::ScaleLength { .. } | Transform::ChangeLength { .. })
    }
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
            Transform::SetLength { ticks: 0 } => Err(TransformError::NoLength),
            Transform::ScaleLength { percent: 0 } => Err(TransformError::BadLengthPercent),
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
    /// Notes were to be given a length of no ticks.
    NoLength,
    /// Notes were to be made 0 percent as long.
    BadLengthPercent,
    /// A move would take the note at `position` to before the start of the project.
    BeforeTheStart { position: String },
    /// A move would take the note at `position` to or past the end of the project, which is `length_bars` long.
    PastTheEnd { position: String, length_bars: u32 },
    /// A move would take the note at `position` out of the clip it is in.
    OutOfItsClip { position: String },
    /// Shortening would leave the note at `position` no length at all.
    TooShort { position: String },
    /// The notes are a drum track's, and the change is of their length, which is nothing to a hit.
    LengthOnDrums,
    /// Every note is already as the transform would leave it.
    NothingToChange,
    /// The project would refuse the note at `position`.
    Refused { position: String, reason: CommandError },
    TooManyNotes { gained: usize, max: usize },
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
            TransformError::NoLength => write!(f, "a note is at least one tick long"),
            TransformError::BadLengthPercent => {
                write!(f, "the percent to scale lengths by must be above 0 (100 leaves them as they are)")
            }
            TransformError::BeforeTheStart { position } => write!(
                f,
                "that would move the note at {position} to before the start of the project. Move by less, or leave \
                 that note out."
            ),
            TransformError::PastTheEnd { position, length_bars } => write!(
                f,
                "that would move the note at {position} past the end of the project, which is {length_bars} bar{} \
                 long. Move by less, or make the project longer with set_project first.",
                if *length_bars == 1 { "" } else { "s" }
            ),
            TransformError::OutOfItsClip { position } => write!(
                f,
                "that would move the note at {position} out of the clip it is in. Move by less, or write the notes \
                 where they should go with write_notes."
            ),
            TransformError::TooShort { position } => write!(
                f,
                "that would leave the note at {position} no length at all. Shorten by less, or leave that note out."
            ),
            TransformError::LengthOnDrums => write!(
                f,
                "those are hits on a drum track, and a hit's length changes nothing: the pad sounds the same however \
                 long the note. To make a beat tighter or looser, change which hits there are or how hard they are hit."
            ),
            TransformError::NothingToChange => {
                write!(f, "nothing would change: the notes are already as that would leave them")
            }
            TransformError::Refused { position, reason } => write!(f, "the note at {position} was refused: {reason}"),
            TransformError::TooManyNotes { gained, max } => f.write_str(&crate::session::too_many_notes_words(*gained, *max)),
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
            let after = self.transform_one(note, transform)?;
            changes |= after != as_it_is(note);
            added.push(after);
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
        let part = Part {
            track,
            start_tick: first - first % bar,
            end_tick: last - last % bar + bar,
            removed,
            added,
        };
        // A transform stands alone: nothing joins it.
        Ok(Variation::of(String::new(), part))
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
        self.track_called(name).map(|t| t.id).map_err(|known| TransformError::UnknownTrack {
            name: name.to_string(),
            known,
        })
    }

    /// `note` as it is after `transform`, where it is on the timeline.
    fn transform_one(&self, note: &TimelineNote, transform: Transform) -> Result<Note, TransformError> {
        let unchanged = as_it_is(note);
        Ok(match transform {
            Transform::Transpose { .. } if note.sound.is_kit() => return Err(TransformError::DrumTrack),
            Transform::Transpose { semitones } => {
                let pitch = i64::from(note.pitch) + i64::from(semitones);
                let pitch = u8::try_from(pitch).ok().filter(|p| *p <= MIDI_MAX).ok_or_else(|| TransformError::OutOfRange {
                    note: pitch_name(note.pitch),
                    position: self.position_at(note.start_tick).to_string(),
                    above: semitones > 0,
                })?;
                Note { pitch, ..unchanged }
            }
            Transform::Quantise { step_ticks } => {
                // The shift, not the place: this may be a later hearing of a note whose clip plays more than once.
                let shift = self.quantise_shift(note.id, step_ticks).ok_or(TransformError::NotThere)?;
                let start_tick = note.start_tick.checked_add_signed(shift).ok_or(TransformError::NotThere)?;
                Note { start_tick, ..unchanged }
            }
            Transform::SetVelocity { velocity } => Note { velocity, ..unchanged },
            // A silent note (velocity 0, from a file) has nothing to scale, and is not made to sound.
            Transform::ScaleVelocity { .. } if note.velocity == 0 => unchanged,
            Transform::ScaleVelocity { percent } => {
                // Rounded to the nearest, halves upward; held within what a sounding note can have.
                let scaled = (u64::from(note.velocity) * u64::from(percent) + 50) / 100;
                let velocity = scaled.clamp(u64::from(MIN_VELOCITY), u64::from(MIDI_MAX)) as u8;
                Note { velocity, ..unchanged }
            }
            Transform::Move { ticks } => {
                let position = || self.position_at(note.start_tick).to_string();
                let start_tick = note
                    .start_tick
                    .checked_add_signed(ticks)
                    .ok_or_else(|| TransformError::BeforeTheStart { position: position() })?;
                if start_tick >= self.length_ticks() {
                    return Err(TransformError::PastTheEnd {
                        position: position(),
                        length_bars: self.length_bars(),
                    });
                }
                // And inside its own clip, as a note moved by hand must stay: where it starts in the clip
                // moves by as much, and a clip that plays in several places is moved in all of them.
                let in_clip = self.note(note.id).ok_or(TransformError::NotThere)?.start_tick;
                let clip_length = self.clip(note.id.clip).ok_or(TransformError::NotThere)?.length_ticks;
                if !in_clip.checked_add_signed(ticks).is_some_and(|moved| moved < clip_length) {
                    return Err(TransformError::OutOfItsClip { position: position() });
                }
                Note { start_tick, ..unchanged }
            }
            // A hit's length is nothing to hear, so a change of it would be a proposal of nothing.
            _ if transform.is_of_length() && note.sound.is_kit() => return Err(TransformError::LengthOnDrums),
            Transform::ChangeLength { ticks } => {
                let duration_ticks = note
                    .duration_ticks
                    .checked_add_signed(ticks)
                    .filter(|length| *length >= 1)
                    .ok_or_else(|| TransformError::TooShort {
                        position: self.position_at(note.start_tick).to_string(),
                    })?;
                Note { duration_ticks, ..unchanged }
            }
            Transform::SetLength { ticks } => Note {
                duration_ticks: ticks,
                ..unchanged
            },
            Transform::ScaleLength { percent } => {
                // Rounded to the nearest tick, halves upward; a note is never made no length at all.
                let scaled = (note.duration_ticks.saturating_mul(u64::from(percent)).saturating_add(50)) / 100;
                Note {
                    duration_ticks: scaled.max(1),
                    ..unchanged
                }
            }
        })
    }
}

/// `note` as a note at its place on the timeline, as it is now.
fn as_it_is(note: &TimelineNote) -> Note {
    Note::new(note.pitch, note.start_tick, note.duration_ticks, note.velocity)
}
