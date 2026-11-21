//! The music as text, for an AI model to read. One note per line:
//! `5.1.000 C3 1/8 v96` (position, pitch, length, velocity).

use std::fmt;

use crate::{NoteRef, PPQ, Position, Project, TimelineNote};

const LEGEND: &str = "Each note line: bar.beat.tick pitch length velocity. \
Bars and beats count from 1; tick is ticks into the beat (960 per quarter note). \
C4 is MIDI note 60. Length is a note value (1/8, dotted 1/8., triplet 1/8t) or exact ticks (420tk).";

const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
/// Note values a length can be named as: 1/1 down to 1/64.
const NOTE_VALUES: [u64; 7] = [1, 2, 4, 8, 16, 32, 64];

/// Why a region could not be read. The message is written for the model, so
/// it can correct the call and try again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegionError {
    BadBarRange { start_bar: u32, end_bar: u32 },
}

impl fmt::Display for RegionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RegionError::BadBarRange { start_bar, end_bar } => write!(
                f,
                "bad bar range: start_bar {start_bar}, end_bar {end_bar}. \
                 Bars count from 1 and end_bar must not be before start_bar."
            ),
        }
    }
}

impl std::error::Error for RegionError {}

/// `bar.beat.tick`, the tick padded to three digits: `5.1.000`.
impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{:03}", self.bar, self.beat, self.tick)
    }
}

fn pitch_name(pitch: u8) -> String {
    format!("{}{}", NOTE_NAMES[pitch as usize % 12], pitch as i32 / 12 - 1)
}

fn length_name(ticks: u64) -> String {
    let whole = PPQ * 4;
    for value in NOTE_VALUES {
        let plain = whole / value;
        if ticks == plain {
            return format!("1/{value}");
        }
        if ticks * 2 == plain * 3 {
            return format!("1/{value}.");
        }
        if ticks * 3 == plain * 2 {
            return format!("1/{value}t");
        }
    }
    format!("{ticks}tk")
}

fn bars(first: u32, last: u32) -> String {
    if first == last {
        format!("bar {first}")
    } else {
        format!("bars {first} to {last}")
    }
}

fn count(notes: usize) -> String {
    if notes == 1 { "1 note".to_string() } else { format!("{notes} notes") }
}

impl Project {
    /// The bar/beat position of an absolute tick: the inverse of `tick_at`.
    pub fn position_at(&self, tick: u64) -> Position {
        let ts = self.time_signature;
        let in_bar = tick % ts.ticks_per_bar();
        Position {
            bar: (tick / ts.ticks_per_bar()) as u32 + 1,
            beat: (in_bar / ts.ticks_per_beat()) as u32 + 1,
            tick: in_bar % ts.ticks_per_beat(),
        }
    }

    /// The notes that start in bars `start_bar..=end_bar` (counted from 1),
    /// as text, under the project facts.
    pub fn read_region(&self, start_bar: u32, end_bar: u32) -> Result<String, RegionError> {
        if start_bar < 1 || end_bar < start_bar {
            return Err(RegionError::BadBarRange { start_bar, end_bar });
        }
        let notes: Vec<TimelineNote> = self
            .timeline_notes()
            .into_iter()
            .filter(|n| (start_bar..=end_bar).contains(&self.position_at(n.start_tick).bar))
            .collect();
        let range = bars(start_bar, end_bar);
        let mut text = self.facts();
        if notes.is_empty() {
            text.push_str(&format!("No notes start in {range}.\n"));
        }
        text.push_str(&self.by_track(&notes, &format!(", {range}")));
        Ok(text)
    }

    /// The notes `selection` names, as text, under the project facts.
    /// References to notes that no longer exist are left out.
    pub fn describe_selection(&self, selection: &[NoteRef]) -> String {
        let notes: Vec<TimelineNote> = self
            .timeline_notes()
            .into_iter()
            .filter(|n| selection.contains(&n.id))
            .collect();
        let mut text = self.facts();
        let (Some(first), Some(last)) = (notes.first(), notes.last()) else {
            text.push_str("Nothing is selected.\n");
            return text;
        };
        let span = bars(self.position_at(first.start_tick).bar, self.position_at(last.start_tick).bar);
        text.push_str(&format!("Selected: {}, {span}\n", count(notes.len())));
        text.push_str(&self.by_track(&notes, ""));
        text
    }

    /// `notes` as lines under a heading per track: `Track "Synth"<scope>: 2 notes`.
    fn by_track(&self, notes: &[TimelineNote], scope: &str) -> String {
        let mut text = String::new();
        for track in &self.tracks {
            let on_track: Vec<&TimelineNote> = notes.iter().filter(|n| n.track == track.id).collect();
            if on_track.is_empty() {
                continue;
            }
            text.push_str(&format!("Track \"{}\"{scope}: {}\n", track.name, count(on_track.len())));
            for note in on_track {
                text.push_str(&self.note_line(note));
            }
        }
        text
    }

    /// The legend and what holds for the whole project.
    fn facts(&self) -> String {
        let ts = self.time_signature;
        let notes = self.timeline_notes();
        let extent = match (notes.first(), notes.iter().map(|n| n.start_tick + n.duration_ticks).max()) {
            (Some(first), Some(end)) => format!(
                "Notes sound in {}.",
                bars(self.position_at(first.start_tick).bar, self.position_at(end.saturating_sub(1)).bar)
            ),
            _ => "The project has no notes.".to_string(),
        };
        format!(
            "{LEGEND}\nTempo {} bpm, time signature {}/{}. Loop: {} up to {}. {extent}\n",
            self.tempo_bpm,
            ts.numerator,
            ts.denominator,
            self.position_at(self.loop_range.0),
            self.position_at(self.loop_range.1),
        )
    }

    fn note_line(&self, note: &TimelineNote) -> String {
        format!(
            "{} {} {} v{}\n",
            self.position_at(note.start_tick),
            pitch_name(note.pitch),
            length_name(note.duration_ticks),
            note.velocity
        )
    }
}
