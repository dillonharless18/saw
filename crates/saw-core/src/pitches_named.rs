use std::collections::BTreeSet;
use std::fmt;
use std::ops::Range;

use crate::commands::{CommandError, span_words};
use crate::bars_and_beats::{BarsAndBeats, BeatRefused};
use crate::notation::{beat_name, pad_in_two_words, pitch_in_words, pitch_or_pad, quoted_name};
use crate::session::notes_starting_in;
use crate::{NoteRef, Project, Sound, TimelineNote, Track, TrackId};

const PITCHES_APART: &str = "Name pitches, or pads on a drum kit's track, separated by commas, such as `G2, A2` or `closed-hat, open-hat`";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadName {
    pub name: String,
    pub problem: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoPitchesThere {
    pub track: String,
    pub bars: String,
    pub asked: Vec<String>,
    pub there: Vec<String>,
    pub repeats_heard: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Aim {
    Select,
    Transform,
}

impl Aim {
    fn verb(self) -> &'static str {
        match self {
            Aim::Select => "select",
            Aim::Transform => "transform",
        }
    }

    fn past_participle(self) -> &'static str {
        match self {
            Aim::Select => "selected",
            Aim::Transform => "transformed",
        }
    }

    fn names_end(self) -> &'static str {
        match self {
            Aim::Select => ", so nothing is selected",
            Aim::Transform => "",
        }
    }
}

pub(crate) fn write_bad_names(f: &mut fmt::Formatter<'_>, names: &[BadName], aim: Aim) -> fmt::Result {
    writeln!(f, "names that are not a pitch or pad here: {}{}. {PITCHES_APART}.", names.len(), aim.names_end())?;
    names.iter().try_for_each(|bad| writeln!(f, "`{}`: {}", bad.name, bad.problem))
}

impl NoPitchesThere {
    pub(crate) fn write(&self, f: &mut fmt::Formatter<'_>, aim: Aim) -> fmt::Result {
        let NoPitchesThere { track, bars, asked, there, repeats_heard } = self;
        write!(f, "no {} starts in {bars} of {}, so there is nothing to {} there; ", asked.join(" or "), quoted_name(track), aim.verb())?;
        match (there.is_empty(), repeats_heard) {
            (false, _) => write!(f, "what starts there: {}. Name one of those, or other bars", there.join(", ")),
            (true, true) => write!(f, "the notes heard there are a loop's repeats, and a note can be {} only in the bars its clip itself plays. Name those bars", aim.past_participle()),
            (true, false) => write!(f, "no notes start there at all. Name other bars"),
        }
    }
}


#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotesStartingInError {
    Track(CommandError),
    Names(Vec<BadName>),
    NoneThere(NoPitchesThere),
    Beats(BeatRefused),
}

impl fmt::Display for NotesStartingInError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NotesStartingInError::Track(refused) => refused.fmt(f),
            NotesStartingInError::Names(names) => write_bad_names(f, names, Aim::Select),
            NotesStartingInError::NoneThere(none) => none.write(f, Aim::Select),
            NotesStartingInError::Beats(BeatRefused::PastTheMeter { beat, time_signature }) => write!(
                f,
                "a bar of {numerator}/{denominator} has {numerator} beats, each {}, so a beat of the selection is 1 to {numerator}, \
                 or 0 for the whole bar (got beat {beat}), so nothing is selected",
                beat_name(time_signature.denominator),
                numerator = time_signature.numerator,
                denominator = time_signature.denominator,
            ),
            NotesStartingInError::Beats(BeatRefused::StartsAfterItsEnd { bar, start_beat, end_beat }) => write!(
                f,
                "the selection must start before it ends, but in bar {bar} it would start on beat {start_beat} and end after \
                 beat {end_beat}, so nothing is selected. Give an end beat the same as the start beat or later"
            ),
            NotesStartingInError::Beats(BeatRefused::Uncounted(refused)) => write!(f, "{refused}, and so nothing is selected"),
        }
    }
}

impl std::error::Error for NotesStartingInError {}

impl NotesStartingInError {
    fn naming(self, where_asked: String) -> Self {
        match self {
            NotesStartingInError::NoneThere(none) => NotesStartingInError::NoneThere(NoPitchesThere { bars: where_asked, ..none }),
            other => other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Pitches {
    Every,
    Only { pitches: BTreeSet<u8>, sound: Sound },
}

impl Pitches {
    pub(crate) fn has(&self, pitch: u8) -> bool {
        match self {
            Pitches::Every => true,
            Pitches::Only { pitches, .. } => pitches.contains(&pitch),
        }
    }
}

fn names_in(text: &str) -> Vec<&str> {
    text.split(',').map(str::trim).filter(|name| !name.is_empty()).collect()
}

fn as_one_word(name: &str, sound: Sound) -> String {
    match name.split_whitespace().collect::<Vec<_>>()[..] {
        [first, second] => pad_in_two_words(first, second, sound).unwrap_or_else(|| name.to_string()),
        _ => name.to_string(),
    }
}

fn pitches_of(names: Vec<&str>, sound: Sound) -> Result<BTreeSet<u8>, Vec<BadName>> {
    let (read, bad): (Vec<_>, Vec<_>) = names
        .into_iter()
        .map(|written| as_one_word(written, sound))
        .map(|name| pitch_or_pad(&name, sound).map_err(|problem| BadName { name, problem }))
        .partition(Result::is_ok);
    if bad.is_empty() { Ok(read.into_iter().filter_map(Result::ok).collect()) } else { Err(bad.into_iter().filter_map(Result::err).collect()) }
}

pub(crate) fn pitches_named_in(text: &str, sound: Sound) -> Result<Pitches, Vec<BadName>> {
    let names = names_in(text);
    if names.is_empty() {
        return Ok(Pitches::Every);
    }
    pitches_of(names, sound).map(|pitches| Pitches::Only { pitches, sound })
}

pub(crate) fn pitches_named(text: &str, track: &Track) -> Result<Pitches, NotesStartingInError> {
    if names_in(text).is_empty() {
        return Ok(Pitches::Every);
    }
    let sound = track.sound_of_notes().map_err(|audio| NotesStartingInError::Track(CommandError::AudioTrack(audio)))?;
    pitches_named_in(text, sound).map_err(NotesStartingInError::Names)
}

pub(crate) fn pitches_in_words(pitches: impl IntoIterator<Item = u8>, sound: Sound) -> Vec<String> {
    pitches.into_iter().collect::<BTreeSet<_>>().into_iter().map(|pitch| pitch_in_words(pitch, sound)).collect()
}

impl Project {
    pub fn notes_starting_in(&self, track: TrackId, ticks: Range<u64>, pitches: &str) -> Result<Vec<NoteRef>, NotesStartingInError> {
        let found = self.track_with(track).ok_or(NotesStartingInError::Track(CommandError::UnknownTrack(track)))?;
        let asked = pitches_named(pitches, found)?;
        let there = notes_starting_in(&self.timeline_notes(), track, (ticks.start, ticks.end));
        let kept: Vec<NoteRef> = there.iter().filter(|note| asked.has(note.pitch)).map(|note| note.id).collect();
        match asked {
            Pitches::Only { pitches, sound } if kept.is_empty() => Err(self.none_there(found, ticks, (&pitches, sound), &there)),
            _ => Ok(kept),
        }
    }

    pub fn notes_starting_in_beats(&self, track: TrackId, span: BarsAndBeats, pitches: &str) -> Result<Vec<NoteRef>, NotesStartingInError> {
        let ticks = span.ticks_in(self.time_signature).map_err(NotesStartingInError::Beats)?;
        self.notes_starting_in(track, ticks, pitches).map_err(|refused| refused.naming(span.in_words(self.time_signature())))
    }

    fn none_there(&self, track: &Track, ticks: Range<u64>, asked: (&BTreeSet<u8>, Sound), there: &[TimelineNote]) -> NotesStartingInError {
        NotesStartingInError::NoneThere(self.no_pitches_there(track, ticks, asked, there))
    }

    pub(crate) fn no_pitches_there(&self, track: &Track, ticks: Range<u64>, (asked, sound): (&BTreeSet<u8>, Sound), there: &[TimelineNote]) -> NoPitchesThere {
        NoPitchesThere {
            track: track.name.clone(),
            bars: span_words(&self.bars_of(ticks.clone())),
            asked: pitches_in_words(asked.iter().copied(), sound),
            there: pitches_in_words(there.iter().map(|note| note.pitch), sound),
            repeats_heard: self.heard_notes_on(track).any(|heard| heard.repeat && ticks.contains(&heard.note.start_tick)),
        }
    }
}
