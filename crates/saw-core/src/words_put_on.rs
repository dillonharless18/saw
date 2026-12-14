use std::fmt;

use crate::lyric::{Lyric, MAX_LYRIC_BYTES};
use crate::session::PLAIN;
use crate::syllables::syllables_of;
use crate::transform::{NOTHING_PROPOSED, TransformError, TransformTarget, whole_bars_holding};
use crate::words_onto_notes::{Step, TimedNote, matched, sung_words};
use crate::{Note, PPQ, Part, Project, TimelineNote, Variation};

#[derive(Debug, Clone, PartialEq)]
pub enum WordsError {
    NoWords,
    Notes(TransformError),
}

impl From<TransformError> for WordsError {
    fn from(refused: TransformError) -> Self {
        WordsError::Notes(refused)
    }
}

impl fmt::Display for WordsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WordsError::NoWords => write!(f, "{NOTHING_PROPOSED}there are no words to put on the notes"),
            WordsError::Notes(refused) => write!(f, "{refused}"),
        }
    }
}

impl std::error::Error for WordsError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WordsLeft {
    pub syllables: usize,
    pub notes: usize,
}

pub(crate) struct WordsPut {
    pub variation: Variation,
    pub left: WordsLeft,
}

pub(crate) fn lyric_cut_to_fit(text: &str) -> Lyric {
    let end = (0..=text.len().min(MAX_LYRIC_BYTES)).rev().find(|&at| text.is_char_boundary(at)).unwrap_or(0);
    Lyric::new(&text[..end]).unwrap_or(Lyric::NONE)
}

fn sung_with(note: &TimelineNote, words: &str) -> Note {
    let played = note.as_played();
    if words.is_empty() { played } else { played.sung(lyric_cut_to_fit(words)) }
}

fn sung_line(mut notes: Vec<TimelineNote>) -> Vec<TimelineNote> {
    notes.sort_by_key(|n| (n.start_tick, std::cmp::Reverse(n.pitch)));
    notes.dedup_by_key(|n| n.start_tick);
    notes
}

impl Project {
    fn timed(&self, note: &TimelineNote) -> TimedNote {
        let ms_per_tick = 60_000.0 / (self.tempo_bpm() * PPQ as f64);
        TimedNote { onset_ms: note.start_tick as f64 * ms_per_tick, length_ms: note.duration_ticks as f64 * ms_per_tick }
    }

    pub(crate) fn words_put_on(&self, target: TransformTarget, words: &str) -> Result<WordsPut, WordsError> {
        let syllables = syllables_of(words);
        if syllables.is_empty() {
            return Err(WordsError::NoWords);
        }
        let targeted = match target {
            TransformTarget::Bars { track, start_bar, end_bar, .. } => self.notes_first_heard_in_bars(track, (start_bar, end_bar))?,
            TransformTarget::Notes(_) => self.targeted(target)?,
        };
        let track = targeted[0].track;
        if targeted.iter().any(|n| n.track != track) {
            return Err(TransformError::SeveralTracks.into());
        }
        let line = sung_line(targeted);
        let timed: Vec<TimedNote> = line.iter().map(|n| self.timed(n)).collect();
        let steps = matched(&timed, &syllables);
        let sung = sung_words(&steps, &syllables, line.len());
        let added: Vec<_> = line.iter().zip(&sung).map(|(note, words)| sung_with(note, words)).collect();
        if added.iter().zip(&line).all(|(after, before)| *after == before.as_played()) {
            return Err(TransformError::NothingToChange.into());
        }
        let bars = whole_bars_holding(line.iter().map(|n| n.start_tick), self.time_signature().ticks_per_bar()).ok_or(TransformError::NothingToChange)?;
        let on = self.track_with(track).expect("a targeted note is on one of the project's tracks");
        let part = Part::taking_notes(on, bars, &line, added);
        let left = WordsLeft {
            syllables: syllables.len() - placed(&steps),
            notes: sung.iter().filter(|words| words.is_empty()).count(),
        };
        Ok(WordsPut { variation: Variation::of(PLAIN.to_string(), part), left })
    }
}

fn placed(steps: &[Step]) -> usize {
    steps
        .iter()
        .map(|step| match *step {
            Step::Span { .. } => 1,
            Step::Share { syllables, .. } => syllables,
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lyric_too_long_for_a_note_is_cut_between_letters() {
        assert_eq!(lyric_cut_to_fit("supercalifragilisticexpialidocious").as_str(), "supercalifragilisticexpialidoci");
        assert_eq!(lyric_cut_to_fit(&"é".repeat(20)).as_str(), "é".repeat(15));
    }
}
