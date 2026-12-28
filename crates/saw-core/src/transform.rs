use std::collections::{BTreeSet, HashSet};
use std::fmt;
use std::ops::Range;

use crate::notation::{bars, bars_long, no_track_named, pad_hit_or_else_pitch, pad_word, pitch_name, quoted, quoted_name};
use crate::pitches_named::{Aim, Pitches, pitches_in_words, pitches_named_in, write_bad_names};
use crate::quantise::{SnapGrid, SwingRefusal, length_keeping_its_end, nearest_step_within, swing_allowed, swung_grid};
use crate::session::PLAIN;
use crate::sound::{kit_pitches, pad_stepped};
use crate::{
    BadName, ClipPlacement, CommandError, NoPitchesThere, MIDI_MAX, NoNotesOnAudio, Note, NoteRef, PADS, Part, Project, RegionError, RepeatsHeard, Sound, TimelineNote, Track, Variation,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransformTarget<'a> {
    Notes(&'a [NoteRef]),
    Bars { track: &'a str, start_bar: u32, end_bar: u32, pitches: &'a str },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transform {
    Transpose { semitones: i32 },
    Quantise { step_ticks: u64 },
    Swing { step_ticks: u64, percent: u32 },
    SetVelocity { velocity: u8 },
    ScaleVelocity { percent: u32 },
    ChangeVelocity { amount: i32 },
    Move { ticks: i64 },
    SetLength { ticks: u64 },
    ScaleLength { percent: u32 },
    ChangeLength { ticks: i64 },
    SnapEnds { step_ticks: u64 },
    ShiftPad { pads: i32 },
}

impl Transform {
    fn is_of_length(self) -> bool {
        matches!(
            self,
            Transform::SetLength { .. } | Transform::ScaleLength { .. } | Transform::ChangeLength { .. } | Transform::SnapEnds { .. }
        )
    }
}

const QUIETEST_SOUNDING_VELOCITY: u8 = 1;

impl Transform {
    fn refused_whatever_the_notes(self) -> Result<(), TransformError> {
        match self {
            Transform::Quantise { step_ticks: 0 } | Transform::SnapEnds { step_ticks: 0 } => Err(TransformError::NoStep),
            Transform::Swing { step_ticks, percent } => swing_allowed(step_ticks, percent).map_err(TransformError::BadSwing),
            Transform::SetVelocity { velocity } if !(QUIETEST_SOUNDING_VELOCITY..=MIDI_MAX).contains(&velocity) => {
                Err(TransformError::BadVelocity { velocity })
            }
            Transform::ScaleVelocity { percent: 0 } => Err(TransformError::BadPercent),
            Transform::SetLength { ticks: 0 } => Err(TransformError::NoLength),
            Transform::ScaleLength { percent: 0 } => Err(TransformError::BadLengthPercent),
            _ => Ok(()),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TransformError {
    NoNotes,
    NotThere,
    SeveralTracks,
    UnknownTrack { name: String, known: Vec<String> },
    Region(RegionError),
    BeyondProject { bars: String, length_bars: u32 },
    OutOfRange { note: String, position: String, above: bool },
    DrumTrack,
    PadsOnPitches,
    PastTheLastPad { hit: String, position: String, above: bool },
    NoStep,
    BadSwing(SwingRefusal),
    BadVelocity { velocity: u8 },
    BadPercent,
    NoLength,
    BadLengthPercent,
    BeforeTheStart { position: String },
    PastTheEnd { position: String, length_bars: u32 },
    OutOfItsClip { position: String, clip: String, edge: ClipEdge },
    TooShort { position: String },
    LengthOnDrums,
    NothingToChange,
    Refused { position: String, reason: CommandError },
    TooManyNotes { gained: usize, max: usize },
    AudioTrack(NoNotesOnAudio),
    AmongVariations { labels: Vec<String> },
    InRepeats(RepeatsHeard),
    PitchNames(Vec<BadName>),
    NoPitchesThere(NoPitchesThere),
    TooManyOperations { asked: usize },
}

struct InBars<'p> {
    track: &'p Track,
    sound: Sound,
    ticks: Range<u64>,
    notes: Vec<TimelineNote>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipEdge {
    Start { bar: u32 },
    End { bar: u32 },
}

impl fmt::Display for ClipEdge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ClipEdge::Start { bar } => write!(f, "starts at bar {bar}"),
            ClipEdge::End { bar } => write!(f, "ends at bar {bar}"),
        }
    }
}

pub(crate) const NOTHING_PROPOSED: &str = "nothing was proposed: ";

pub const MAX_TRANSFORM_OPERATIONS: usize = 20;

pub fn within_the_operations_cap(asked: usize) -> Result<(), TransformError> {
    if asked > MAX_TRANSFORM_OPERATIONS { Err(TransformError::TooManyOperations { asked }) } else { Ok(()) }
}

fn beyond_the_range(above: bool) -> (&'static str, String) {
    if above { ("above the highest note", pitch_name(MIDI_MAX)) } else { ("below the lowest note", pitch_name(0)) }
}

fn the_clip_called(name: &str) -> String {
    if name.is_empty() { "its clip".to_string() } else { format!("the clip {}", quoted_name(name)) }
}

fn past_the_last_pad(above: bool) -> (&'static str, String) {
    if above { ("top", pad_word(PADS[PADS.len() - 1])) } else { ("bottom", pad_word(PADS[0])) }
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
            TransformError::UnknownTrack { name, known } => f.write_str(&no_track_named(name, known)),
            TransformError::Region(e) => e.fmt(f),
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
                 To move hits to other pads, use shift_pad, which moves each hit a number of pads up or down the kit.",
            ),
            TransformError::PadsOnPitches => f.write_str(
                "those are notes on a track of pitches, not hits on a drum kit's pads, so there is no next pad to \
                 move them to. To move them up or down, use transpose.",
            ),
            TransformError::PastTheLastPad { hit, position, above } => {
                let (end, last_pad) = past_the_last_pad(*above);
                write!(
                    f,
                    "that would take the {hit} at {position} past the {end} pad, the {last_pad}. Shift by fewer pads, \
                     or leave that hit out."
                )
            }
            TransformError::NoStep => f.write_str("the step to snap to has no length"),
            TransformError::BadSwing(refusal) => write!(f, "{refusal}"),
            TransformError::BadVelocity { velocity } => {
                write!(f, "a velocity is {QUIETEST_SOUNDING_VELOCITY} to {MIDI_MAX} (got {velocity})")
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
            TransformError::OutOfItsClip { position, clip, edge } => write!(
                f,
                "the note at {position} would leave {}, which {edge}. Move by less, or write the notes where they \
                 should go with write_notes.",
                the_clip_called(clip)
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
            TransformError::Refused { reason, .. } if reason.names_no_note() => write!(f, "{reason}"),
            TransformError::Refused { position, reason } => write!(f, "the note at {position} was refused: {reason}"),
            TransformError::InRepeats(repeats) => write!(f, "{}.", repeats.changed_by("transform")),
            TransformError::TooManyNotes { gained, max } => f.write_str(&crate::session::too_many_notes_words(*gained, *max)),
            TransformError::AmongVariations { labels } => write!(
                f,
                "your open proposal offers variations ({}), and a transform changes the music as one change, so it \
                 cannot join them. Write the changed notes into each variation, or finish the proposal and transform \
                 again to start a new one, which sets this one aside (the user can bring it back).",
                quoted(labels)
            ),
            TransformError::AudioTrack(refusal) => write!(f, "{refusal}"),
            TransformError::PitchNames(names) => write_bad_names(f, names, Aim::Transform),
            TransformError::NoPitchesThere(none) => none.write(f, Aim::Transform),
            TransformError::TooManyOperations { asked } => write!(
                f,
                "one transform_notes call does at most {MAX_TRANSFORM_OPERATIONS} operations, and this one asks for {asked}. Send \
                 the first {MAX_TRANSFORM_OPERATIONS} now and the rest in another call, which joins the open proposal."
            ),
        }
    }
}

impl std::error::Error for TransformError {}

impl Project {
    pub(crate) fn notes_referred_to(&self, refs: &[NoteRef]) -> Option<Vec<TimelineNote>> {
        let mut notes = referred_to(self.timeline_notes(), refs)?;
        keep_where_first_heard(&mut notes);
        Some(notes)
    }

    pub(crate) fn transformed(&self, target: TransformTarget, transforms: &[Transform]) -> Result<Variation, TransformError> {
        transforms.iter().try_for_each(|transform| transform.refused_whatever_the_notes())?;
        let notes = self.targeted(target)?;
        let track = notes[0].track;
        if notes.iter().any(|n| n.track != track) {
            return Err(TransformError::SeveralTracks);
        }
        let added: Vec<Note> = notes.iter().map(|note| self.transformed_by_each(note, transforms)).collect::<Result<_, _>>()?;
        if added.iter().zip(&notes).all(|(after, before)| *after == before.as_played()) {
            return Err(TransformError::NothingToChange);
        }
        let starts_before_and_after = notes.iter().map(|n| n.start_tick).chain(added.iter().map(|n| n.start_tick));
        let bars = whole_bars_holding(starts_before_and_after, self.time_signature().ticks_per_bar()).ok_or(TransformError::NothingToChange)?;
        let on = self.track_with(track).expect("a targeted note is on one of the project's tracks");
        let part = Part::taking_notes(on, bars, &notes, added);
        Ok(Variation::of(PLAIN.to_string(), part))
    }

    pub(crate) fn targeted(&self, target: TransformTarget) -> Result<Vec<TimelineNote>, TransformError> {
        let notes = match target {
            TransformTarget::Notes(refs) => {
                let mut notes = referred_to(self.timeline_notes(), refs).ok_or(TransformError::NotThere)?;
                keep_where_first_heard(&mut notes);
                notes
            }
            TransformTarget::Bars { track, start_bar, end_bar, pitches } => self.pitches_in_bars(track, (start_bar, end_bar), pitches)?,
        };
        if notes.is_empty() {
            return Err(TransformError::NoNotes);
        }
        Ok(notes)
    }

    fn starting_in_bars(&self, track: &str, bars: (u32, u32)) -> Result<InBars<'_>, TransformError> {
        let in_bars = self.first_heard_in_bars(track, bars)?;
        self.not_into_repeats(in_bars.track, in_bars.ticks.clone()).map_err(TransformError::InRepeats)?;
        Ok(in_bars)
    }

    pub(crate) fn notes_first_heard_in_bars(&self, track: &str, bars: (u32, u32)) -> Result<Vec<TimelineNote>, TransformError> {
        let notes = self.first_heard_in_bars(track, bars)?.notes;
        if notes.is_empty() {
            return Err(TransformError::NoNotes);
        }
        Ok(notes)
    }

    fn first_heard_in_bars(&self, track: &str, (start_bar, end_bar): (u32, u32)) -> Result<InBars<'_>, TransformError> {
        let track = self.track_named(track)?;
        let sound = track.sound_of_notes().map_err(TransformError::AudioTrack)?;
        let (start_tick, end_tick) = self.bar_range(start_bar, end_bar).map_err(TransformError::Region)?;
        if end_bar > self.length_bars() {
            return Err(TransformError::BeyondProject {
                bars: bars(start_bar, end_bar),
                length_bars: self.length_bars(),
            });
        }
        let ticks = start_tick..end_tick;
        let mut notes: Vec<TimelineNote> =
            self.timeline_notes().into_iter().filter(|n| n.track == track.id && ticks.contains(&n.start_tick)).collect();
        keep_where_first_heard(&mut notes);
        Ok(InBars { track, sound, ticks, notes })
    }

    fn pitches_in_bars(&self, track: &str, bars: (u32, u32), pitches: &str) -> Result<Vec<TimelineNote>, TransformError> {
        let in_bars = self.starting_in_bars(track, bars)?;
        let asked = pitches_named_in(pitches, in_bars.sound).map_err(TransformError::PitchNames)?;
        let kept: Vec<TimelineNote> = in_bars.notes.iter().filter(|note| asked.has(note.pitch)).cloned().collect();
        match asked {
            Pitches::Only { pitches, sound } if kept.is_empty() => Err(TransformError::NoPitchesThere(self.no_pitches_there(
                in_bars.track,
                in_bars.ticks,
                (&pitches, sound),
                &in_bars.notes,
            ))),
            _ => Ok(kept),
        }
    }

    pub fn pitches_starting_nowhere_in_words(&self, target: TransformTarget) -> Result<Option<String>, TransformError> {
        let missed = self.pitches_starting_nowhere(target)?;
        Ok((!missed.is_empty()).then(|| format!("No {} starts in those bars, so none was changed.", missed.join(" or "))))
    }

    pub fn pitches_starting_nowhere(&self, target: TransformTarget) -> Result<Vec<String>, TransformError> {
        let TransformTarget::Bars { track, start_bar, end_bar, pitches } = target else {
            return Ok(Vec::new());
        };
        let in_bars = self.starting_in_bars(track, (start_bar, end_bar))?;
        let Pitches::Only { pitches, sound } = pitches_named_in(pitches, in_bars.sound).map_err(TransformError::PitchNames)? else {
            return Ok(Vec::new());
        };
        let there: BTreeSet<u8> = in_bars.notes.iter().map(|note| note.pitch).collect();
        Ok(pitches_in_words(pitches.difference(&there).copied(), sound))
    }

    fn track_named(&self, name: &str) -> Result<&Track, TransformError> {
        self.track_called(name).map_err(|known| TransformError::UnknownTrack {
            name: name.to_string(),
            known,
        })
    }

    fn transformed_by_each(&self, first_heard: &TimelineNote, transforms: &[Transform]) -> Result<Note, TransformError> {
        let last = transforms
            .iter()
            .try_fold(*first_heard, |note, transform| self.transform_one(first_heard, &note, *transform).map(|changed| note.played_as(changed)))?;
        Ok(last.as_played())
    }

    fn transform_one(&self, first_heard: &TimelineNote, note: &TimelineNote, transform: Transform) -> Result<Note, TransformError> {
        if let Some(refusal) = refused_for_its_sound(note.sound, transform) {
            return Err(refusal);
        }
        let unchanged = note.as_played();
        match transform {
            Transform::Transpose { semitones } => self.transposed(note, semitones),
            Transform::Quantise { step_ticks } => self.quantised(first_heard, note, step_ticks),
            Transform::Swing { step_ticks, percent } => self.swung(first_heard, note, step_ticks, percent),
            Transform::SetVelocity { velocity } => Ok(Note { velocity, ..unchanged }),
            Transform::ScaleVelocity { percent } => Ok(Note {
                velocity: scaled_velocity(note.velocity, percent),
                ..unchanged
            }),
            Transform::ChangeVelocity { amount } => Ok(Note {
                velocity: changed_velocity(note.velocity, amount),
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
            Transform::SnapEnds { step_ticks } => Ok(Note {
                duration_ticks: snapped_length(note.start_tick, note.duration_ticks, step_ticks),
                ..unchanged
            }),
            Transform::ShiftPad { pads } => self.pad_shifted(note, pads),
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
        Ok(Note { pitch, ..note.as_played() })
    }

    fn pad_shifted(&self, note: &TimelineNote, pads: i32) -> Result<Note, TransformError> {
        let above = pads > 0;
        let pitch = pad_stepped(&kit_pitches(), note.pitch, pads).ok_or_else(|| TransformError::PastTheLastPad {
            hit: pad_hit_or_else_pitch(note),
            position: self.position_of(note),
            above,
        })?;
        Ok(Note { pitch, ..note.as_played() })
    }

    fn quantised(&self, first_heard: &TimelineNote, note: &TimelineNote, step_ticks: u64) -> Result<Note, TransformError> {
        let shift_of_every_hearing = self.shift_onto(first_heard, note, SnapGrid::Straight { step: step_ticks })?;
        let start_tick = note.start_tick.checked_add_signed(shift_of_every_hearing).ok_or(TransformError::NotThere)?;
        Ok(Note { start_tick, ..note.as_played() })
    }

    fn swung(&self, first_heard: &TimelineNote, note: &TimelineNote, step_ticks: u64, percent: u32) -> Result<Note, TransformError> {
        let grid = swung_grid(step_ticks, percent, self.time_signature().ticks_per_bar()).map_err(TransformError::BadSwing)?;
        let shift_of_every_hearing = self.shift_onto(first_heard, note, grid)?;
        let start_tick = note.start_tick.checked_add_signed(shift_of_every_hearing).ok_or(TransformError::NotThere)?;
        Ok(Note {
            start_tick,
            duration_ticks: length_keeping_its_end(note.start_tick, note.duration_ticks, start_tick),
            ..note.as_played()
        })
    }

    fn shift_onto(&self, first_heard: &TimelineNote, note: &TimelineNote, grid: SnapGrid) -> Result<i64, TransformError> {
        let moved_since = note.start_tick as i64 - first_heard.start_tick as i64;
        self.quantise_shift(note.id, moved_since, grid).ok_or(TransformError::NotThere)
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
        if let Some(edge) = self.clip_edge_crossed(note, ticks)? {
            return Err(TransformError::OutOfItsClip {
                position: self.position_of(note),
                clip: self.clip_name(note.id.clip),
                edge,
            });
        }
        Ok(Note { start_tick, ..note.as_played() })
    }

    fn clip_edge_crossed(&self, note: &TimelineNote, ticks: i64) -> Result<Option<ClipEdge>, TransformError> {
        let clip_length = self.clip(note.id.clip).ok_or(TransformError::NotThere)?.length_ticks;
        let placed = self.placement_hearing(note, clip_length).ok_or(TransformError::NotThere)?;
        let start_in_clip = placed.to_clip(note.start_tick, clip_length).ok_or(TransformError::NotThere)?;
        let clip_ticks = placed.clip_ticks(clip_length);
        let edge = match start_in_clip.checked_add_signed(ticks).filter(|moved| *moved >= clip_ticks.start) {
            None => ClipEdge::Start { bar: self.bars_played_by(placed).first },
            Some(moved) if moved >= clip_ticks.end => ClipEdge::End { bar: self.bars_played_by(placed).last },
            Some(_) => return Ok(None),
        };
        Ok(Some(edge))
    }

    fn placement_hearing(&self, note: &TimelineNote, clip_length: u64) -> Option<ClipPlacement> {
        let track = self.track_with(note.track)?;
        track.placements.iter().find(|p| p.clip == note.id.clip && p.to_clip(note.start_tick, clip_length).is_some()).copied()
    }

    fn lengthened(&self, note: &TimelineNote, ticks: i64) -> Result<Note, TransformError> {
        let duration_ticks = changed_length(note.duration_ticks, ticks)
            .ok_or_else(|| TransformError::TooShort { position: self.position_of(note) })?;
        Ok(Note { duration_ticks, ..note.as_played() })
    }
}

fn refused_for_its_sound(sound: Sound, transform: Transform) -> Option<TransformError> {
    if sound.is_kit() { refused_on_a_kit(transform) } else { refused_on_pitches(transform) }
}

fn refused_on_pitches(transform: Transform) -> Option<TransformError> {
    matches!(transform, Transform::ShiftPad { .. }).then_some(TransformError::PadsOnPitches)
}

fn refused_on_a_kit(transform: Transform) -> Option<TransformError> {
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
const ROUNDS_HALVES_UP: u64 = HUNDRED_PERCENT / 2;
const SILENT: u8 = 0;
const SHORTEST_TICKS: u64 = 1;

fn scaled_velocity(velocity: u8, percent: u32) -> u8 {
    if velocity == SILENT {
        return SILENT;
    }
    let scaled = (u64::from(velocity) * u64::from(percent) + ROUNDS_HALVES_UP) / HUNDRED_PERCENT;
    scaled.clamp(u64::from(QUIETEST_SOUNDING_VELOCITY), u64::from(MIDI_MAX)) as u8
}

fn changed_velocity(velocity: u8, amount: i32) -> u8 {
    let quietest = velocity.min(QUIETEST_SOUNDING_VELOCITY);
    let loudest = velocity.max(MIDI_MAX);
    let changed = i64::from(velocity) + i64::from(amount);
    changed.clamp(i64::from(quietest), i64::from(loudest)) as u8
}

fn scaled_length(duration_ticks: u64, percent: u32) -> u64 {
    let scaled = (duration_ticks.saturating_mul(u64::from(percent)).saturating_add(ROUNDS_HALVES_UP)) / HUNDRED_PERCENT;
    scaled.max(SHORTEST_TICKS)
}

fn changed_length(duration_ticks: u64, ticks: i64) -> Option<u64> {
    duration_ticks.checked_add_signed(ticks).filter(|length| *length >= SHORTEST_TICKS)
}

fn snapped_length(start_tick: u64, duration_ticks: u64, step_ticks: u64) -> u64 {
    nearest_step_within(start_tick.saturating_add(duration_ticks), step_ticks, start_tick + 1..) - start_tick
}

fn referred_to(on_timeline: Vec<TimelineNote>, refs: &[NoteRef]) -> Option<Vec<TimelineNote>> {
    let there: HashSet<NoteRef> = on_timeline.iter().map(|n| n.id).collect();
    if refs.iter().any(|r| !there.contains(r)) {
        return None;
    }
    let wanted: HashSet<&NoteRef> = refs.iter().collect();
    Some(on_timeline.into_iter().filter(|n| wanted.contains(&n.id)).collect())
}

fn keep_where_first_heard(notes: &mut Vec<TimelineNote>) {
    let mut seen: HashSet<NoteRef> = HashSet::with_capacity(notes.len());
    notes.retain(|n| seen.insert(n.id));
}

pub(crate) fn whole_bars_holding(starts: impl Iterator<Item = u64> + Clone, bar: u64) -> Option<(u64, u64)> {
    let first = starts.clone().min()?;
    let last = starts.max()?;
    Some((first - first % bar, last - last % bar + bar))
}

#[cfg(test)]
mod tests {
    use super::{
        changed_length, changed_velocity, refused_for_its_sound, scaled_length, scaled_velocity, snapped_length, transposed_pitch,
        whole_bars_holding,
    };
    use crate::{Sound, Transform, TransformError};

    const BAR: u64 = 3_840;
    const SIXTEENTH: u64 = 240;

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
    fn a_velocity_is_changed_by_the_same_amount_as_the_hand_changes_it() {
        assert_eq!([changed_velocity(100, 10), changed_velocity(60, 10)], [110, 70]);
        assert_eq!([changed_velocity(100, -10), changed_velocity(60, -10)], [90, 50]);
    }

    #[test]
    fn a_changed_velocity_stops_at_the_loudest_and_the_quietest_a_note_can_be() {
        assert_eq!([changed_velocity(120, 10), changed_velocity(60, 10)], [127, 70]);
        assert_eq!([changed_velocity(5, -10), changed_velocity(60, -10)], [1, 50]);
        assert_eq!(changed_velocity(64, i32::MAX), 127);
        assert_eq!(changed_velocity(64, i32::MIN), 1);
    }

    #[test]
    fn a_velocity_already_beyond_what_the_keys_reach_is_not_pulled_back_by_a_step_the_other_way() {
        assert_eq!(changed_velocity(0, -10), 0);
        assert_eq!(changed_velocity(0, 10), 10);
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
    fn a_snapped_end_goes_to_the_nearest_line_of_the_step_and_the_start_stays() {
        assert_eq!(snapped_length(0, 1_060, SIXTEENTH), 960);
        assert_eq!(snapped_length(0, 1_100, SIXTEENTH), 1_200);
        assert_eq!(snapped_length(100, 860, SIXTEENTH), 860);
    }

    #[test]
    fn a_snapped_end_halfway_between_two_lines_goes_to_the_later_one() {
        assert_eq!(snapped_length(0, 1_080, SIXTEENTH), 1_200);
    }

    #[test]
    fn an_end_whose_nearest_line_is_on_or_before_its_start_goes_to_the_first_line_after_the_start() {
        assert_eq!(snapped_length(10, 90, SIXTEENTH), 230);
        assert_eq!(snapped_length(240, 50, SIXTEENTH), 240);
        assert_eq!(snapped_length(230, 5, SIXTEENTH), 10);
    }

    #[test]
    fn a_drum_track_refuses_a_transpose_and_a_change_of_length_only() {
        let kit = Sound::DrumKit;
        assert_eq!(refused_for_its_sound(kit, Transform::Transpose { semitones: 2 }), Some(TransformError::DrumTrack));
        for of_length in [
            Transform::SetLength { ticks: 10 },
            Transform::ScaleLength { percent: 50 },
            Transform::ChangeLength { ticks: -1 },
            Transform::SnapEnds { step_ticks: SIXTEENTH },
        ] {
            assert_eq!(refused_for_its_sound(kit, of_length), Some(TransformError::LengthOnDrums), "{of_length:?}");
        }
        for allowed in [
            Transform::Quantise { step_ticks: 240 },
            Transform::SetVelocity { velocity: 90 },
            Transform::ScaleVelocity { percent: 50 },
            Transform::ChangeVelocity { amount: -10 },
            Transform::Move { ticks: 240 },
            Transform::ShiftPad { pads: 1 },
        ] {
            assert_eq!(refused_for_its_sound(kit, allowed), None, "{allowed:?}");
        }
        assert_eq!(refused_for_its_sound(Sound::Synth, Transform::Transpose { semitones: 2 }), None);
    }

    #[test]
    fn a_track_of_pitches_refuses_a_shift_of_pad_only() {
        assert_eq!(refused_for_its_sound(Sound::Synth, Transform::ShiftPad { pads: 1 }), Some(TransformError::PadsOnPitches));
        assert_eq!(refused_for_its_sound(Sound::Bass, Transform::ShiftPad { pads: -1 }), Some(TransformError::PadsOnPitches));
        assert_eq!(refused_for_its_sound(Sound::Synth, Transform::SetLength { ticks: 10 }), None);
    }

    #[test]
    fn a_transform_spans_whole_bars_from_the_earliest_start_to_the_latest_and_no_notes_span_no_bars() {
        assert_eq!(whole_bars_holding([2 * BAR + 5, 100].into_iter(), BAR), Some((0, 3 * BAR)));
        assert_eq!(whole_bars_holding([BAR].into_iter(), BAR), Some((BAR, 2 * BAR)));
        assert_eq!(whole_bars_holding([2 * BAR - 1, BAR].into_iter(), BAR), Some((BAR, 2 * BAR)));
        assert_eq!(whole_bars_holding(std::iter::empty(), BAR), None);
    }
}
