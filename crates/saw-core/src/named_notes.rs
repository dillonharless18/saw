use std::collections::HashSet;
use std::fmt;
use std::ops::Range;

use crate::commands::CommandError;
use crate::notation::{BadLine, bars, pad_in_two_words, pitch_name, pitch_or_pad, pad_word, quoted_name};
use crate::{NoteRef, Pad, Project, Sound, TimelineNote, Track, TrackId};

const NEAREST_TO_NAME: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NamedNotesError {
    Track(CommandError),
    NoneNamed,
    Lines(Vec<BadLine>),
}

const ONE_NOTE_PER_LINE: &str = "Each line names one note as read_region lists it: its bar.beat.tick and its pitch, \
or its pad on a drum kit's track, such as `3.2.240 C5` or `5.1.000 snare`";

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
    heard_in_repeats: Vec<TimelineNote>,
}

fn pitch_in_words(pitch: u8, sound: Sound) -> String {
    Pad::at_pitch(pitch).filter(|_| sound.is_kit()).map_or_else(|| pitch_name(pitch), pad_word)
}

fn position_and_pitch_of(line: &str, sound: Sound) -> Result<(String, String), String> {
    let mut parts: Vec<String> = line.split_whitespace().map(str::to_string).collect();
    let pad_written_apart = matches!(parts.len(), 3 | 5).then(|| pad_in_two_words(&parts[1], &parts[2], sound)).flatten();
    if let Some(pad) = pad_written_apart {
        parts.splice(1..3, [pad]);
    }
    if !matches!(parts.len(), 2 | 4) {
        return Err(format!("expected the position and the pitch, or the pad on a drum kit, such as `3.2.240 C5`; found {} part(s)", parts.len()));
    }
    let pitch = parts.swap_remove(1);
    Ok((parts.swap_remove(0), pitch))
}

impl Project {
    pub fn notes_named(&self, track: TrackId, text: &str) -> Result<Vec<NoteRef>, NamedNotesError> {
        let on = self.on_the_track(track).map_err(NamedNotesError::Track)?;
        let lines: Vec<(usize, &str)> = text.lines().enumerate().map(|(index, line)| (index + 1, line.trim())).filter(|(_, line)| !line.is_empty()).collect();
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
        let heard_in_repeats = self.heard_notes().into_iter().filter(|heard| heard.repeat && heard.note.track == track).map(|heard| heard.note).collect();
        Ok(OnTheTrack { track: found, sound, notes, heard_in_repeats })
    }

    fn notes_a_line_names(&self, line: &str, on: &OnTheTrack) -> Result<Vec<NoteRef>, String> {
        let (position, pitch) = position_and_pitch_of(line, on.sound)?;
        let tick = self.parse_position(&position)?;
        let pitch = pitch_or_pad(&pitch, on.sound)?;
        let there: Vec<NoteRef> = on.notes.iter().filter(|note| note.start_tick == tick && note.pitch == pitch).map(|note| note.id).collect();
        if !there.is_empty() {
            return Ok(there);
        }
        match self.repeats_covering(on.track, tick) {
            Some(repeating) => Err(self.in_repeats_words(on, repeating, tick, pitch)),
            None => Err(self.nothing_there_words(on, tick, pitch)),
        }
    }

    fn repeats_covering(&self, track: &Track, tick: u64) -> Option<Repeating> {
        track.placements.iter().find_map(|placed| {
            let clip = self.clip(placed.clip)?;
            let repeats = placed.repeats(clip.length_ticks);
            repeats.contains(&tick).then(|| Repeating {
                clip_name: clip.name().to_string(),
                played: placed.ticks_played(clip.length_ticks),
                repeats: repeats.start..repeats.end.min(self.length_ticks()),
            })
        })
    }

    fn bars_in_words(&self, ticks: &Range<u64>) -> String {
        bars(self.position_at(ticks.start).bar, self.position_at(ticks.end.saturating_sub(1).max(ticks.start)).bar)
    }

    fn in_repeats_words(&self, on: &OnTheTrack, repeating: Repeating, tick: u64, pitch: u8) -> String {
        let words = format!(
            "{} of {} repeat {} of {}, and a note heard in a repeat cannot be selected",
            self.bars_in_words(&repeating.repeats),
            quoted_name(&on.track.name),
            self.bars_in_words(&repeating.played),
            quoted_name(&repeating.clip_name),
        );
        let heard = on.heard_in_repeats.iter().find(|note| note.start_tick == tick && note.pitch == pitch);
        let source = heard.and_then(|heard| on.notes.iter().find(|note| note.id == heard.id));
        match source {
            Some(note) => format!("{words}; every repeat plays the clip's note at {}", self.note_named_as(note, on.sound)),
            None => words,
        }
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

struct Repeating {
    clip_name: String,
    played: Range<u64>,
    repeats: Range<u64>,
}
