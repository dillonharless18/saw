//! The music as text, for an AI model to read. One note per line:
//! `5.1.000 C3 1/8 v96` (position, pitch, length, velocity).

use std::fmt;

use crate::{Key, Note, NoteRef, PADS, PPQ, Position, Project, TimelineNote};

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

/// The kit's pads, each with the pitch its hits are written as: `kick C2, snare C#2, …`.
pub(crate) fn pads_with_pitches() -> String {
    let named = PADS.map(|pad| format!("{} {}", pad.name(), pitch_name(pad.pitch())));
    named.join(", ")
}

pub(crate) fn pitch_name(pitch: u8) -> String {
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

pub(crate) fn bars(first: u32, last: u32) -> String {
    if first == last {
        format!("bar {first}")
    } else {
        format!("bars {first} to {last}")
    }
}

/// The note a time signature's lower number names, with its article.
pub(crate) fn beat_name(denominator: u8) -> String {
    match denominator {
        2 => "a half note".to_string(),
        4 => "a quarter note".to_string(),
        8 => "an eighth note".to_string(),
        16 => "a sixteenth note".to_string(),
        other => format!("a 1/{other} note"),
    }
}

fn count(notes: usize) -> String {
    if notes == 1 { "1 note".to_string() } else { format!("{notes} notes") }
}

/// One project setting in words: what it is called, its value, and the
/// value's unit when the unit is worth saying once ("4 → 8 bars").
#[derive(Debug, PartialEq)]
pub(crate) struct SettingInWords {
    name: &'static str,
    value: String,
    unit: &'static str,
}

impl Key {
    /// "C minor", "F# major pentatonic": the root as the notes are written here, then the scale.
    pub(crate) fn in_words(&self) -> String {
        format!("{} {}", NOTE_NAMES[self.root() as usize], self.scale().name.to_lowercase())
    }

    /// The key with its notes, lowest first from C: "A minor (C D E F G A B)".
    pub fn described(&self) -> String {
        let notes: Vec<&str> = self.pitch_classes().iter().map(|class| NOTE_NAMES[*class as usize]).collect();
        format!("{} ({})", self.in_words(), notes.join(" "))
    }
}

impl SettingInWords {
    /// "Length 4 → 8 bars": this setting before, `after` now.
    pub(crate) fn changed_to(&self, after: &SettingInWords) -> String {
        let with_unit = |s: &SettingInWords| format!("{} {}", s.value, s.unit).trim_end().to_string();
        if self.unit == after.unit {
            format!("{} {} → {}", self.name, self.value, with_unit(after))
        } else {
            format!("{} {} → {}", self.name, with_unit(self), with_unit(after))
        }
    }
}

impl Project {
    /// The length, the loop, the tempo and the key in words, in that order,
    /// for saying what a change of settings did.
    pub(crate) fn settings_in_words(&self) -> [SettingInWords; 4] {
        let bar = self.time_signature.ticks_per_bar();
        let (start, end) = self.loop_range;
        let on_bar_lines = start % bar == 0 && end % bar == 0;
        let looped = if on_bar_lines {
            bars((start / bar) as u32 + 1, (end / bar) as u32)
        } else {
            format!("{} up to {}", self.position_at(start), self.position_at(end))
        };
        [
            SettingInWords {
                name: "Length",
                value: self.length_bars.to_string(),
                unit: if self.length_bars == 1 { "bar" } else { "bars" },
            },
            SettingInWords {
                name: "Loop",
                value: looped,
                unit: "",
            },
            SettingInWords {
                name: "Tempo",
                value: self.tempo_bpm.to_string(),
                unit: "bpm",
            },
            SettingInWords {
                name: "Key",
                value: self.key.map_or("none".to_string(), |key| key.in_words()),
                unit: "",
            },
        ]
    }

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

    /// Bars `start_bar..=end_bar` (counted from 1) as `[start, end)` ticks.
    pub(crate) fn bar_range(&self, start_bar: u32, end_bar: u32) -> Result<(u64, u64), RegionError> {
        if start_bar < 1 || end_bar < start_bar {
            return Err(RegionError::BadBarRange { start_bar, end_bar });
        }
        let bar = self.time_signature.ticks_per_bar();
        Ok(((start_bar as u64 - 1) * bar, end_bar as u64 * bar))
    }

    /// The notes that start in bars `start_bar..=end_bar` (counted from 1),
    /// as text, under the project facts.
    pub fn read_region(&self, start_bar: u32, end_bar: u32) -> Result<String, RegionError> {
        let (start_tick, end_tick) = self.bar_range(start_bar, end_bar)?;
        let notes: Vec<TimelineNote> = self
            .timeline_notes()
            .into_iter()
            .filter(|n| (start_tick..end_tick).contains(&n.start_tick))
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
    /// References to notes that no longer exist, or that lie hidden beyond
    /// the project's end, are left out.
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
            // What the track plays, where it is not the synth. A kit's hits are
            // written as pitches until they are written by pad name: say which is which.
            let sound = match track.sound.told_as() {
                None => String::new(),
                Some(what) if track.sound.is_kit() => format!(" ({what}: {})", pads_with_pitches()),
                Some(what) => format!(" ({what})"),
            };
            text.push_str(&format!("Track \"{}\"{sound}{scope}: {}\n", track.name, count(on_track.len())));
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
            (Some(first), Some(end)) => {
                // A note ringing past the end of the project stops sounding there.
                let last_tick = end.min(self.length_ticks()).saturating_sub(1);
                format!(
                    "Notes sound in {}.",
                    bars(self.position_at(first.start_tick).bar, self.position_at(last_tick).bar)
                )
            }
            _ => "The project has no notes.".to_string(),
        };
        // The legend counts ticks per quarter note; say so when the beat is not a quarter.
        let beat = match ts.denominator {
            4 => String::new(),
            other => format!(
                " (a beat is {}, {} ticks; the tempo still counts quarter notes a minute)",
                beat_name(other),
                ts.ticks_per_beat()
            ),
        };
        let length = match self.length_bars {
            1 => "1 bar".to_string(),
            bars => format!("{bars} bars"),
        };
        let key = match self.key {
            Some(key) => format!("Key: {}.", key.described()),
            None => "No key is set.".to_string(),
        };
        format!(
            "{LEGEND}\nTempo {} bpm, time signature {}/{}{beat}. Loop: {} up to {}. {extent} The project is {length} long. {key}\n",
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

/// One line of note text that could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadLine {
    /// Counted from 1, blank lines included.
    pub line: usize,
    pub text: String,
    pub problem: String,
}

/// Why note text could not be read: every bad line, so all of them can be
/// fixed in one go. The message is written for the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotesError {
    pub lines: Vec<BadLine>,
}

impl fmt::Display for NotesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "Could not read {} of the note lines; nothing was written. Each line must be: bar.beat.tick pitch length velocity, \
             for example `5.1.000 C3 1/8 v96`.",
            self.lines.len()
        )?;
        for bad in &self.lines {
            writeln!(f, "line {} `{}`: {}", bad.line, bad.text, bad.problem)?;
        }
        Ok(())
    }
}

impl std::error::Error for NotesError {}

/// Semitones above C of each note letter.
fn letter_semitones(letter: char) -> Option<i32> {
    Some(match letter.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    })
}

fn parse_pitch(text: &str) -> Result<u8, String> {
    let problem = || {
        format!("pitch `{text}` is not a note name from C-1 to G9, such as C3, F#4 or Bb2")
    };
    let mut chars = text.chars();
    let mut semitones = chars.next().and_then(letter_semitones).ok_or_else(problem)?;
    let mut octave = chars.as_str();
    if let Some(rest) = octave.strip_prefix('#') {
        semitones += 1;
        octave = rest;
    } else if let Some(rest) = octave.strip_prefix('b') {
        semitones -= 1;
        octave = rest;
    }
    // Model text: an absurd octave must be an error, not an overflow.
    let octave: i32 = octave.parse().ok().filter(|o| (-1..=9).contains(o)).ok_or_else(problem)?;
    u8::try_from((octave + 1) * 12 + semitones)
        .ok()
        .filter(|pitch| *pitch <= 127)
        .ok_or_else(problem)
}

fn parse_length(text: &str) -> Result<u64, String> {
    let problem = || {
        format!(
            "length `{text}` is not a note value from 1/1 to 1/64 (optionally dotted `1/8.` or triplet `1/8t`) \
             or a tick count of at least 1 such as `420tk`"
        )
    };
    let lower = text.to_ascii_lowercase();
    if let Some(ticks) = lower.strip_suffix("tk") {
        return ticks.parse().ok().filter(|t| *t >= 1).ok_or_else(problem);
    }
    let value = lower.strip_prefix("1/").ok_or_else(problem)?;
    let (value, numerator, denominator) = if let Some(v) = value.strip_suffix('.') {
        (v, 3, 2)
    } else if let Some(v) = value.strip_suffix('t') {
        (v, 2, 3)
    } else {
        (value, 1, 1)
    };
    let value: u64 = value.parse().map_err(|_| problem())?;
    if !NOTE_VALUES.contains(&value) {
        return Err(problem());
    }
    Ok(PPQ * 4 / value * numerator / denominator)
}

fn parse_velocity(text: &str) -> Result<u8, String> {
    text.strip_prefix(['v', 'V'])
        .and_then(|v| v.parse().ok())
        .filter(|v| *v <= 127)
        .ok_or_else(|| format!("velocity `{text}` must be v0 to v127, such as v96"))
}

impl Project {
    /// Read note lines as the formatter writes them (`5.1.000 C3 1/8 v96`)
    /// into notes with absolute start ticks. Blank lines are skipped.
    pub fn parse_notes(&self, text: &str) -> Result<Vec<Note>, NotesError> {
        let mut notes = Vec::new();
        let mut bad = Vec::new();
        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            match self.parse_note(line) {
                Ok(note) => notes.push(note),
                Err(problem) => bad.push(BadLine {
                    line: index + 1,
                    text: line.to_string(),
                    problem,
                }),
            }
        }
        if bad.is_empty() { Ok(notes) } else { Err(NotesError { lines: bad }) }
    }

    fn parse_note(&self, line: &str) -> Result<Note, String> {
        let parts: Vec<&str> = line.split_whitespace().collect();
        let [position, pitch, length, velocity] = parts[..] else {
            return Err(format!(
                "expected 4 parts (position pitch length velocity), found {}",
                parts.len()
            ));
        };
        Ok(Note {
            start_tick: self.parse_position(position)?,
            pitch: parse_pitch(pitch)?,
            duration_ticks: parse_length(length)?,
            velocity: parse_velocity(velocity)?,
        })
    }

    fn parse_position(&self, text: &str) -> Result<u64, String> {
        let ts = self.time_signature;
        let numbers: Vec<Option<u64>> = text.split('.').map(|n| n.parse().ok()).collect();
        let [Some(bar), Some(beat), Some(tick)] = numbers[..] else {
            return Err(format!("position `{text}` must be bar.beat.tick in numbers, such as 5.1.000"));
        };
        if bar < 1 || bar > u32::MAX as u64 {
            return Err(format!("position `{text}`: bars count from 1"));
        }
        if beat < 1 || beat > ts.numerator as u64 {
            return Err(format!(
                "position `{text}`: beat must be 1 to {} in {}/{}",
                ts.numerator, ts.numerator, ts.denominator
            ));
        }
        if tick >= ts.ticks_per_beat() {
            return Err(format!(
                "position `{text}`: tick must be 0 to {} (ticks into the beat)",
                ts.ticks_per_beat() - 1
            ));
        }
        Ok(self.tick_at(Position::new(bar as u32, beat as u32, tick)))
    }
}
