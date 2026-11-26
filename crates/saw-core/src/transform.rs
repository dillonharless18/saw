//! Transforms: changing notes that exist (their pitch, their place in
//! time, their length, how hard they are played) without writing them out again. Worked
//! out here as a variation, which the session proposes like any other.

use std::fmt;

use crate::notation::{bars, bars_long, pitch_name, quoted};
use crate::{CommandError, MIDI_MAX, Note, NoteRef, Part, Project, RegionError, Sound, TimelineNote, TrackId, Variation};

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

const NOTHING_PROPOSED: &str = "nothing was proposed: ";

fn beyond_the_range(above: bool) -> (&'static str, String) {
    if above { ("above the highest note", pitch_name(MIDI_MAX)) } else { ("below the lowest note", pitch_name(0)) }
}

impl fmt::Display for TransformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(NOTHING_PROPOSED)?;
        match self {
            TransformError::NoNotes => f.write_str("there are no notes there to change"),
            TransformError::NotThere => f.write_str(
                "one of those notes is no longer in the project. Read the bars again and name them by track and bars.",
            ),
            TransformError::SeveralTracks => f.write_str("those notes are on more than one track; change one track at a time"),
            TransformError::UnknownTrack { name, known } => {
                write!(f, "there is no track named \"{name}\". Tracks: {}.", quoted(known))
            }
            TransformError::Region(e) => write!(f, "{e}"),
            TransformError::BeyondProject { bars, length_bars } => {
                write!(f, "{bars} reaches beyond the end of the project, which is {} long", bars_long(*length_bars))
            }
            TransformError::OutOfRange { note, position, above } => {
                let (beyond, last_there_is) = beyond_the_range(*above);
                write!(
                    f,
                    "that would take {note} at {position} {beyond} there is ({last_there_is}). Transpose by less, or leave that note out."
                )
            }
            TransformError::DrumTrack => f.write_str(
                "those are hits on a drum track, and a hit is not transposed: each is a pad, not a pitch. \
                 To change which pads are hit, write the bars again.",
            ),
            TransformError::NoStep => f.write_str("the step to quantise to has no length"),
            TransformError::BadVelocity { velocity } => {
                write!(f, "a velocity is {MIN_VELOCITY} to {MIDI_MAX} (got {velocity})")
            }
            TransformError::BadPercent => {
                f.write_str("the percent to scale velocities by must be above 0 (100 leaves them as they are)")
            }
            TransformError::NoLength => f.write_str("a note is at least one tick long"),
            TransformError::BadLengthPercent => {
                f.write_str("the percent to scale lengths by must be above 0 (100 leaves them as they are)")
            }
            TransformError::BeforeTheStart { position } => write!(
                f,
                "that would move the note at {position} to before the start of the project. Move by less, or leave \
                 that note out."
            ),
            TransformError::PastTheEnd { position, length_bars } => write!(
                f,
                "that would move the note at {position} past the end of the project, which is {} long. Move by less, \
                 or make the project longer with set_project first.",
                bars_long(*length_bars)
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
            TransformError::LengthOnDrums => f.write_str(
                "those are hits on a drum track, and a hit's length changes nothing: the pad sounds the same however \
                 long the note. To make a beat tighter or looser, change which hits there are or how hard they are hit.",
            ),
            TransformError::NothingToChange => {
                f.write_str("nothing would change: the notes are already as that would leave them")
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
        if let Some(refusal) = refused_on_a_drum_track(note.sound, transform) {
            return Err(refusal);
        }
        let unchanged = as_it_is(note);
        match transform {
            Transform::Transpose { semitones } => self.transposed(note, semitones),
            Transform::Quantise { step_ticks } => self.quantised(note, step_ticks),
            Transform::SetVelocity { velocity } => Ok(Note { velocity, ..unchanged }),
            Transform::ScaleVelocity { percent } => Ok(Note {
                velocity: scaled_velocity(note.velocity, percent),
                ..unchanged
            }),
            Transform::Move { ticks } => self.moved(note, ticks),
            Transform::ChangeLength { ticks } => self.lengthened(note, ticks),
            Transform::SetLength { ticks } => Ok(Note {
                duration_ticks: ticks,
                ..unchanged
            }),
            Transform::ScaleLength { percent } => Ok(Note {
                duration_ticks: scaled_length(note.duration_ticks, percent),
                ..unchanged
            }),
        }
    }

    fn position_of(&self, note: &TimelineNote) -> String {
        self.position_at(note.start_tick).to_string()
    }

    fn transposed(&self, note: &TimelineNote, semitones: i32) -> Result<Note, TransformError> {
        let pitch = transposed_pitch(note.pitch, semitones).ok_or_else(|| TransformError::OutOfRange {
            note: pitch_name(note.pitch),
            position: self.position_of(note),
            above: semitones > 0,
        })?;
        Ok(Note { pitch, ..as_it_is(note) })
    }

    fn quantised(&self, note: &TimelineNote, step_ticks: u64) -> Result<Note, TransformError> {
        let shift_of_every_hearing = self.quantise_shift(note.id, step_ticks).ok_or(TransformError::NotThere)?;
        let start_tick = note.start_tick.checked_add_signed(shift_of_every_hearing).ok_or(TransformError::NotThere)?;
        Ok(Note { start_tick, ..as_it_is(note) })
    }

    fn moved(&self, note: &TimelineNote, ticks: i64) -> Result<Note, TransformError> {
        let start_tick = note
            .start_tick
            .checked_add_signed(ticks)
            .ok_or_else(|| TransformError::BeforeTheStart { position: self.position_of(note) })?;
        if start_tick >= self.length_ticks() {
            return Err(TransformError::PastTheEnd {
                position: self.position_of(note),
                length_bars: self.length_bars(),
            });
        }
        if !self.stays_in_its_clip(note.id, ticks)? {
            return Err(TransformError::OutOfItsClip { position: self.position_of(note) });
        }
        Ok(Note { start_tick, ..as_it_is(note) })
    }

    fn stays_in_its_clip(&self, note: NoteRef, ticks: i64) -> Result<bool, TransformError> {
        let start_in_clip = self.note(note).ok_or(TransformError::NotThere)?.start_tick;
        let clip_length = self.clip(note.clip).ok_or(TransformError::NotThere)?.length_ticks;
        Ok(start_in_clip.checked_add_signed(ticks).is_some_and(|moved| moved < clip_length))
    }

    fn lengthened(&self, note: &TimelineNote, ticks: i64) -> Result<Note, TransformError> {
        let duration_ticks = changed_length(note.duration_ticks, ticks)
            .ok_or_else(|| TransformError::TooShort { position: self.position_of(note) })?;
        Ok(Note { duration_ticks, ..as_it_is(note) })
    }
}

fn refused_on_a_drum_track(sound: Sound, transform: Transform) -> Option<TransformError> {
    if !sound.is_kit() {
        return None;
    }
    match transform {
        Transform::Transpose { .. } => Some(TransformError::DrumTrack),
        _ if transform.is_of_length() => Some(TransformError::LengthOnDrums),
        _ => None,
    }
}

fn transposed_pitch(pitch: u8, semitones: i32) -> Option<u8> {
    let pitch = i64::from(pitch) + i64::from(semitones);
    u8::try_from(pitch).ok().filter(|p| *p <= MIDI_MAX)
}

const HUNDRED_PERCENT: u64 = 100;
const HALF_A_PERCENT_ROUNDS_UP: u64 = 50;
const SILENT: u8 = 0;
const SHORTEST_TICKS: u64 = 1;

fn scaled_velocity(velocity: u8, percent: u32) -> u8 {
    if velocity == SILENT {
        return SILENT;
    }
    let scaled = (u64::from(velocity) * u64::from(percent) + HALF_A_PERCENT_ROUNDS_UP) / HUNDRED_PERCENT;
    scaled.clamp(u64::from(MIN_VELOCITY), u64::from(MIDI_MAX)) as u8
}

fn scaled_length(duration_ticks: u64, percent: u32) -> u64 {
    let scaled = (duration_ticks.saturating_mul(u64::from(percent)).saturating_add(HALF_A_PERCENT_ROUNDS_UP)) / HUNDRED_PERCENT;
    scaled.max(SHORTEST_TICKS)
}

fn changed_length(duration_ticks: u64, ticks: i64) -> Option<u64> {
    duration_ticks.checked_add_signed(ticks).filter(|length| *length >= SHORTEST_TICKS)
}

/// `note` as a note at its place on the timeline, as it is now.
fn as_it_is(note: &TimelineNote) -> Note {
    Note::new(note.pitch, note.start_tick, note.duration_ticks, note.velocity)
}

#[cfg(test)]
mod tests {
    use super::{changed_length, refused_on_a_drum_track, scaled_length, scaled_velocity, transposed_pitch};
    use crate::{Sound, Transform, TransformError};

    #[test]
    fn a_pitch_is_transposed_within_c_minus_1_to_g9() {
        assert_eq!(transposed_pitch(120, 7), Some(127));
        assert_eq!(transposed_pitch(120, 8), None);
        assert_eq!(transposed_pitch(5, -5), Some(0));
        assert_eq!(transposed_pitch(5, -6), None);
    }

    #[test]
    fn a_silent_note_stays_silent_however_it_is_scaled() {
        assert_eq!(scaled_velocity(0, 200), 0);
    }

    #[test]
    fn a_scaled_velocity_rounds_halves_up_and_stays_between_1_and_127() {
        assert_eq!(scaled_velocity(99, 50), 50);
        assert_eq!(scaled_velocity(98, 50), 49);
        assert_eq!(scaled_velocity(1, 10), 1);
        assert_eq!(scaled_velocity(127, 200), 127);
    }

    #[test]
    fn a_scaled_length_rounds_halves_up_to_the_tick_and_is_never_none() {
        assert_eq!(scaled_length(3, 50), 2);
        assert_eq!(scaled_length(960, 50), 480);
        assert_eq!(scaled_length(1, 10), 1);
        assert_eq!(scaled_length(u64::MAX, 200), u64::MAX / 100);
    }

    #[test]
    fn a_length_is_changed_by_an_amount_and_never_to_none() {
        assert_eq!(changed_length(10, 5), Some(15));
        assert_eq!(changed_length(10, -9), Some(1));
        assert_eq!(changed_length(10, -10), None);
        assert_eq!(changed_length(10, -11), None);
    }

    #[test]
    fn a_drum_track_refuses_a_transpose_and_a_change_of_length_only() {
        let kit = Sound::DrumKit;
        assert_eq!(refused_on_a_drum_track(kit, Transform::Transpose { semitones: 2 }), Some(TransformError::DrumTrack));
        for of_length in [
            Transform::SetLength { ticks: 10 },
            Transform::ScaleLength { percent: 50 },
            Transform::ChangeLength { ticks: -1 },
        ] {
            assert_eq!(refused_on_a_drum_track(kit, of_length), Some(TransformError::LengthOnDrums), "{of_length:?}");
        }
        for allowed in [
            Transform::Quantise { step_ticks: 240 },
            Transform::SetVelocity { velocity: 90 },
            Transform::ScaleVelocity { percent: 50 },
            Transform::Move { ticks: 240 },
        ] {
            assert_eq!(refused_on_a_drum_track(kit, allowed), None, "{allowed:?}");
        }
        assert_eq!(refused_on_a_drum_track(Sound::Synth, Transform::Transpose { semitones: 2 }), None);
    }
}
