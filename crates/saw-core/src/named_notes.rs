use std::collections::HashSet;
use std::fmt;
use std::ops::Range;

use crate::commands::{CommandError, span_words};
use crate::notation::{BadLine, lines_with_words, pad_called, pad_word, pitch_name, pitch_or_pad, quoted_name};
use crate::{ClipPlacement, NoteRef, Pad, Project, Sound, TimelineNote, Track, TrackId};

const NEAREST_TO_NAME: usize = 3;

const ONE_NOTE_PER_LINE: &str = "Each line names one note as read_region lists it: its bar.beat.tick and its pitch, \
or its pad on a drum kit's track, such as `3.2.240 C5` or `5.1.000 snare`";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NamedNotesError {
    Track(CommandError),
    NoneNamed,
    Lines(Vec<BadLine>),
}

impl fmt::Display for NamedNotesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NamedNotesError::Track(refused) => refused.fmt(f),
            NamedNotesError::NoneNamed => write!(f, "no note is named, so nothing is selected. {ONE_NOTE_PER_LINE}."),
            NamedNotesError::Lines(lines) => {
                writeln!(f, "{} of the lines found no note, so nothing is selected. {ONE_NOTE_PER_LINE}.", lines.len())?;
                lines.iter().try_for_each(|bad| writeln!(f, "line {} `{}`: {}", bad.line, bad.text, bad.problem))
            }
        }
    }
}

impl std::error::Error for NamedNotesError {}

struct OnTheTrack<'a> {
    track: &'a Track,
    sound: Sound,
    notes: Vec<TimelineNote>,
}

struct Repeating {
    placement: ClipPlacement,
    clip_name: String,
    played: Range<u64>,
    repeats: Range<u64>,
}

fn pitch_in_words(pitch: u8, sound: Sound) -> String {
    Pad::at_pitch(pitch).filter(|_| sound.is_kit()).map_or_else(|| pitch_name(pitch), pad_word)
}

fn position_and_pitch_of(line: &str) -> Result<(&str, String), String> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    let pad_written_apart = matches!(parts.len(), 3 | 5)
        .then(|| format!("{}-{}", parts[1], parts[2]))
        .filter(|joined| pad_called(joined).is_some());
    if let Some(pad) = pad_written_apart {
        return Ok((parts[0], pad));
    }
    match parts[..] {
        [position, pitch] | [position, pitch, _, _] => Ok((position, pitch.to_string())),
        _ => Err(format!(
            "expected the position and the pitch, or the pad on a drum kit, such as `3.2.240 C5`, optionally followed by \
             the length and velocity; found {} part(s)",
            parts.len()
        )),
    }
}

impl Project {
    pub fn notes_named(&self, track: TrackId, text: &str) -> Result<Vec<NoteRef>, NamedNotesError> {
        let on = self.on_the_track(track).map_err(NamedNotesError::Track)?;
        let lines: Vec<(usize, &str)> = lines_with_words(text).collect();
        if lines.is_empty() {
            return Err(NamedNotesError::NoneNamed);
        }
        let mut named = HashSet::new();
        let mut bad = Vec::new();
        for (number, line) in lines {
            match self.notes_a_line_names(line, &on) {
                Ok(found) => named.extend(found),
                Err(problem) => bad.push(BadLine { line: number, text: line.to_string(), problem }),
            }
        }
        if !bad.is_empty() {
            return Err(NamedNotesError::Lines(bad));
        }
        Ok(on.notes.iter().map(|note| note.id).filter(|id| named.contains(id)).collect())
    }

    fn on_the_track(&self, track: TrackId) -> Result<OnTheTrack<'_>, CommandError> {
        let found = self.track_with(track).ok_or(CommandError::UnknownTrack(track))?;
        let sound = found.sound_of_notes().map_err(CommandError::AudioTrack)?;
        let notes = self.timeline_notes().into_iter().filter(|note| note.track == track).collect();
        Ok(OnTheTrack { track: found, sound, notes })
    }

    fn notes_a_line_names(&self, line: &str, on: &OnTheTrack) -> Result<Vec<NoteRef>, String> {
        let (position, pitch) = position_and_pitch_of(line)?;
        let tick = self.parse_position(position)?;
        let pitch = pitch_or_pad(&pitch, on.sound)?;
        let there: Vec<NoteRef> = on.notes.iter().filter(|note| note.start_tick == tick && note.pitch == pitch).map(|note| note.id).collect();
        if !there.is_empty() {
            return Ok(there);
        }
        match self.repeats_covering(on.track, tick) {
            Some(repeating) => Err(self.in_repeats_words(on, &repeating, tick, pitch)),
            None => Err(self.nothing_there_words(on, tick, pitch)),
        }
    }

    fn repeats_covering(&self, track: &Track, tick: u64) -> Option<Repeating> {
        let project_end = self.length_ticks();
        let repeating_at = |placement: &ClipPlacement, length_ticks: u64| tick < project_end && placement.repeats(length_ticks).contains(&tick);
        let placement = self.placement_where(track, repeating_at)?;
        let length_ticks = self.length_of(placement.clip)?;
        let repeats = placement.repeats(length_ticks);
        Some(Repeating {
            placement,
            clip_name: self.clip(placement.clip)?.name().to_string(),
            played: placement.ticks_played(length_ticks),
            repeats: repeats.start..repeats.end.min(project_end),
        })
    }

    fn in_repeats_words(&self, on: &OnTheTrack, repeating: &Repeating, tick: u64, pitch: u8) -> String {
        let words = format!(
            "{} of {} repeat {} of {}, and a note heard in a repeat cannot be selected",
            span_words(&self.bars_of(repeating.repeats.clone())),
            quoted_name(&on.track.name),
            span_words(&self.bars_of(repeating.played.clone())),
            quoted_name(&repeating.clip_name),
        );
        match self.note_a_repeat_plays(on, repeating, tick, pitch) {
            Some(note) => format!("{words}; every repeat plays the clip's note at {}", self.note_named_as(note, on.sound)),
            None => words,
        }
    }

    fn note_a_repeat_plays<'a>(&self, on: &'a OnTheTrack, repeating: &Repeating, tick: u64, pitch: u8) -> Option<&'a TimelineNote> {
        let heard = self.heard_notes().into_iter().find(|heard| {
            heard.repeat && heard.note.track == on.track.id && heard.note.id.clip == repeating.placement.clip && heard.note.start_tick == tick && heard.note.pitch == pitch
        })?;
        on.notes.iter().find(|note| note.id == heard.note.id)
    }

    fn note_named_as(&self, note: &TimelineNote, sound: Sound) -> String {
        format!("{} {}", self.position_at(note.start_tick), pitch_in_words(note.pitch, sound))
    }

    fn nothing_there_words(&self, on: &OnTheTrack, tick: u64, pitch: u8) -> String {
        let wanted = format!("no {} starts at {} on {}", pitch_in_words(pitch, on.sound), self.position_at(tick), quoted_name(&on.track.name));
        let mut nearest: Vec<&TimelineNote> = on.notes.iter().collect();
        nearest.sort_by_key(|note| (note.start_tick.abs_diff(tick), note.timeline_order()));
        nearest.truncate(NEAREST_TO_NAME);
        if nearest.is_empty() {
            return format!("{wanted}, which has no notes");
        }
        nearest.sort_by_key(|note| note.timeline_order());
        let near: Vec<String> = nearest.into_iter().map(|note| self.note_named_as(note, on.sound)).collect();
        format!("{wanted}; nearest: {}", near.join(", "))
    }
}
