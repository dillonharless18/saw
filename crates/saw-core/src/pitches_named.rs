use std::collections::BTreeSet;
use std::fmt;
use std::ops::Range;

use crate::commands::{CommandError, span_words};
use crate::notation::{pitch_in_words, pitch_or_pad, quoted_name};
use crate::session::notes_starting_in;
use crate::{NoteRef, Project, Sound, TimelineNote, Track, TrackId};

const PITCHES_APART: &str = "Name pitches, or pads on a drum kit's track, separated by commas, such as `G2, A2` or `closed-hat, open-hat`";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadName {
    pub name: String,
    pub problem: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotesStartingInError {
    Track(CommandError),
    Names(Vec<BadName>),
    NoneThere { track: String, bars: String, asked: Vec<String>, there: Vec<String> },
}

impl fmt::Display for NotesStartingInError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NotesStartingInError::Track(refused) => refused.fmt(f),
            NotesStartingInError::Names(names) => {
                writeln!(f, "{} of the names is not a pitch or pad here, so nothing is selected. {PITCHES_APART}.", names.len())?;
                names.iter().try_for_each(|bad| writeln!(f, "`{}`: {}", bad.name, bad.problem))
            }
            NotesStartingInError::NoneThere { track, bars, asked, there } => {
                write!(f, "no {} starts in {bars} of {}, so there is nothing to select there; ", asked.join(" or "), quoted_name(track))?;
                if there.is_empty() { write!(f, "no notes start there at all") } else { write!(f, "what starts there: {}", there.join(", ")) }
            }
        }
    }
}

impl std::error::Error for NotesStartingInError {}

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

fn names_in(text: &str) -> Vec<String> {
    text.split(',').map(|name| name.split_whitespace().collect::<Vec<_>>().join("-")).filter(|name| !name.is_empty()).collect()
}

fn pitches_of(names: Vec<String>, sound: Sound) -> Result<BTreeSet<u8>, Vec<BadName>> {
    let (read, bad): (Vec<_>, Vec<_>) = names.into_iter().map(|name| pitch_or_pad(&name, sound).map_err(|problem| BadName { name, problem })).partition(Result::is_ok);
    if bad.is_empty() { Ok(read.into_iter().filter_map(Result::ok).collect()) } else { Err(bad.into_iter().filter_map(Result::err).collect()) }
}

pub(crate) fn pitches_named(text: &str, track: &Track) -> Result<Pitches, NotesStartingInError> {
    let names = names_in(text);
    if names.is_empty() {
        return Ok(Pitches::Every);
    }
    let sound = track.sound_of_notes().map_err(|audio| NotesStartingInError::Track(CommandError::AudioTrack(audio)))?;
    pitches_of(names, sound).map(|pitches| Pitches::Only { pitches, sound }).map_err(NotesStartingInError::Names)
}

fn pitches_in_words(pitches: impl IntoIterator<Item = u8>, sound: Sound) -> Vec<String> {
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

    fn none_there(&self, track: &Track, ticks: Range<u64>, (asked, sound): (&BTreeSet<u8>, Sound), there: &[TimelineNote]) -> NotesStartingInError {
        NotesStartingInError::NoneThere {
            track: track.name.clone(),
            bars: span_words(&self.bars_of(ticks)),
            asked: pitches_in_words(asked.iter().copied(), sound),
            there: pitches_in_words(there.iter().map(|note| note.pitch), sound),
        }
    }
}
