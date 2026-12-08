use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::fmt;
use crate::commands::CommandError;
use crate::notation::{BadLine, lines_with_words, pad_called, pitch_in_words, pitch_or_pad, quoted_name};
use crate::repeats::{Repeating, reaches_into};
use crate::{ClipId, NoteRef, Project, Sound, TimelineNote, Track, TrackId};

const NEAREST_TO_NAME: usize = 3;
pub const MAX_NAMED_NOTE_LINES: usize = 10_000;

const ONE_NOTE_PER_LINE: &str = "Each line names one note as read_region lists it: its bar.beat.tick and its pitch, \
or its pad on a drum kit's track, such as `3.2.240 C5` or `5.1.000 snare`";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NamedNotesError {
    Track(CommandError),
    NoneNamed,
    TooManyLines,
    Lines(Vec<BadLine>),
}

impl fmt::Display for NamedNotesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NamedNotesError::Track(refused) => refused.fmt(f),
            NamedNotesError::NoneNamed => write!(f, "no note is named, so nothing is selected. {ONE_NOTE_PER_LINE}."),
            NamedNotesError::TooManyLines => write!(
                f,
                "a selection names at most {MAX_NAMED_NOTE_LINES} notes, one a line, so nothing is selected; name fewer, or select by bars and pitches"
            ),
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
    at_place: HashMap<(u64, u8), Vec<NoteRef>>,
    by_id: HashMap<NoteRef, usize>,
    in_timeline_order: Vec<usize>,
    repeats: Vec<Repeating>,
    played_in_repeats: OnceCell<HashMap<(ClipId, u64, u8), NoteRef>>,
}

impl<'a> OnTheTrack<'a> {
    fn new(track: &'a Track, sound: Sound, notes: Vec<TimelineNote>, repeats: Vec<Repeating>) -> Self {
        let mut at_place: HashMap<(u64, u8), Vec<NoteRef>> = HashMap::new();
        let mut by_id = HashMap::new();
        for (index, note) in notes.iter().enumerate() {
            at_place.entry((note.start_tick, note.pitch)).or_default().push(note.id);
            by_id.entry(note.id).or_insert(index);
        }
        let mut in_timeline_order: Vec<usize> = (0..notes.len()).collect();
        in_timeline_order.sort_by_key(|index| notes[*index].timeline_order());
        OnTheTrack { track, sound, notes, at_place, by_id, in_timeline_order, repeats, played_in_repeats: OnceCell::new() }
    }

    fn repeats_covering(&self, tick: u64) -> Option<&Repeating> {
        self.repeats.iter().find(|repeating| reaches_into(&repeating.repeats, &(tick..tick + 1)))
    }

    fn note(&self, id: NoteRef) -> Option<&TimelineNote> {
        self.by_id.get(&id).map(|index| &self.notes[*index])
    }

    fn nearest(&self, tick: u64) -> Vec<&TimelineNote> {
        let start_of = |index: &usize| self.notes[*index].start_tick;
        let order = &self.in_timeline_order;
        let from = order.partition_point(|index| start_of(index) < tick);
        let mut nearest: Vec<&TimelineNote> = order[from..].iter().take(NEAREST_TO_NAME).map(|index| &self.notes[*index]).collect();
        let mut before = from;
        let mut taken_before = 0;
        while taken_before < NEAREST_TO_NAME && before > 0 {
            let latest_start = start_of(&order[before - 1]);
            let first_starting_then = order[..before].partition_point(|index| start_of(index) < latest_start);
            let take = (NEAREST_TO_NAME - taken_before).min(before - first_starting_then);
            nearest.extend(order[first_starting_then..first_starting_then + take].iter().map(|index| &self.notes[*index]));
            taken_before += take;
            before = first_starting_then;
        }
        nearest.sort_by_key(|note| (note.start_tick.abs_diff(tick), note.timeline_order()));
        nearest.truncate(NEAREST_TO_NAME);
        nearest.sort_by_key(|note| note.timeline_order());
        nearest
    }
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
        let lines: Vec<(usize, &str)> = lines_with_words(text).take(MAX_NAMED_NOTE_LINES + 1).collect();
        if lines.len() > MAX_NAMED_NOTE_LINES {
            return Err(NamedNotesError::TooManyLines);
        }
        let on = self.on_the_track(track).map_err(NamedNotesError::Track)?;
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
        let (found, sound) = self.track_taking_notes(track)?;
        let notes = self.timeline_notes().into_iter().filter(|note| note.track == track).collect();
        Ok(OnTheTrack::new(found, sound, notes, self.repeats_on(found)))
    }

    fn notes_a_line_names(&self, line: &str, on: &OnTheTrack) -> Result<Vec<NoteRef>, String> {
        let (position, pitch) = position_and_pitch_of(line)?;
        let tick = self.parse_position(position)?;
        let pitch = pitch_or_pad(&pitch, on.sound)?;
        if let Some(there) = on.at_place.get(&(tick, pitch)) {
            return Ok(there.clone());
        }
        match on.repeats_covering(tick) {
            Some(repeating) => Err(self.in_repeats_words(on, repeating, tick, pitch)),
            None => Err(self.nothing_there_words(on, tick, pitch)),
        }
    }

    fn in_repeats_words(&self, on: &OnTheTrack, repeating: &Repeating, tick: u64, pitch: u8) -> String {
        let words = format!(
            "{}, and a note heard in a repeat cannot be selected",
            self.repeats_heard(on.track, repeating)
        );
        match self.note_a_repeat_plays(on, repeating, tick, pitch) {
            Some(note) => format!("{words}; every repeat plays the clip's note at {}", self.note_named_as(note, on.sound)),
            None => words,
        }
    }

    fn note_a_repeat_plays<'a>(&self, on: &'a OnTheTrack, repeating: &Repeating, tick: u64, pitch: u8) -> Option<&'a TimelineNote> {
        let played = on.played_in_repeats.get_or_init(|| self.played_in_the_repeats_of(on.track));
        let id = played.get(&(repeating.placement.clip, tick, pitch))?;
        on.note(*id)
    }

    fn played_in_the_repeats_of(&self, track: &Track) -> HashMap<(ClipId, u64, u8), NoteRef> {
        let mut played = HashMap::new();
        for heard in self.heard_notes_on(track).filter(|heard| heard.repeat) {
            played.entry((heard.note.id.clip, heard.note.start_tick, heard.note.pitch)).or_insert(heard.note.id);
        }
        played
    }

    fn note_named_as(&self, note: &TimelineNote, sound: Sound) -> String {
        format!("{} {}", self.position_at(note.start_tick), pitch_in_words(note.pitch, sound))
    }

    fn nothing_there_words(&self, on: &OnTheTrack, tick: u64, pitch: u8) -> String {
        let wanted = format!("no {} starts at {} on {}", pitch_in_words(pitch, on.sound), self.position_at(tick), quoted_name(&on.track.name));
        let nearest = on.nearest(tick);
        if nearest.is_empty() {
            return format!("{wanted}, which has no notes");
        }
        let near: Vec<String> = nearest.into_iter().map(|note| self.note_named_as(note, on.sound)).collect();
        format!("{wanted}; nearest: {}", near.join(", "))
    }
}
