//! The music as text, for an AI model to read. One note per line:
//! `5.1.000 C3 1/8 v96` (position, pitch, length, velocity).

use std::fmt;

use crate::{Key, MAX_TICKS, Note, NoteRef, PADS, PPQ, Pad, Position, Project, Sound, TimelineNote, Track, TrackId};

const LEGEND: &str = "Each note line: bar.beat.tick pitch length velocity. \
Bars and beats count from 1; tick is ticks into the beat (960 per quarter note). \
C4 is MIDI note 60. Length is a note value (1/8, dotted 1/8., triplet 1/8t) or exact ticks (420tk). \
On a drum kit's track the pad that is hit stands in place of the pitch (kick, closed-hat), and the length changes nothing.";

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

/// The kit's pads, each with the pitch its row is at, for the user (who
/// sees pitches) and not the model (which writes `pad_words`): `kick C2, snare C#2, …`.
pub(crate) fn pads_with_pitches() -> String {
    let named = PADS.map(|pad| format!("{} {}", pad.name(), pitch_name(pad.pitch())));
    named.join(", ")
}

/// A pad as the model reads and writes it: its name as one word (`closed-hat`).
fn pad_word(pad: Pad) -> String {
    pad.name().replace(' ', "-")
}

/// The kit's pads as the model writes them, lowest first: `kick, snare, …`.
pub(crate) fn pad_words() -> String {
    PADS.map(pad_word).join(", ")
}

/// The pad `word` names, however its words are joined and in any case: `closed-hat`, `Closed_Hat`.
fn pad_called(word: &str) -> Option<Pad> {
    let wanted = word.to_ascii_lowercase().replace('_', "-");
    PADS.into_iter().find(|pad| pad_word(*pad) == wanted)
}

/// What a track is to the model: `a bass`, or for a kit `a drum kit: kick, snare, …` (the words it is written
/// with). `a synth` for the synth, which is what a track is taken to be where nothing is said.
fn sound_in_words(sound: Sound) -> String {
    match sound.told_as() {
        None => "a synth".to_string(),
        Some(what) if sound.is_kit() => format!("{what}: {}", pad_words()),
        Some(what) => what.to_string(),
    }
}

/// How many notes there are and how many in each bar, from the bar (from 1)
/// each starts in, in order: `3 notes, by bar 1:2 3:1`, or `no notes`. Bars
/// in a row with the same count are said once (`1-8:4`), so that a long,
/// even track is a short line.
fn bar_counts(bars_in_order: impl Iterator<Item = u64>) -> String {
    let per_bar = notes_per_bar(bars_in_order);
    if per_bar.is_empty() {
        return "no notes".to_string();
    }
    let total: usize = per_bar.iter().map(|(_, count)| count).sum();
    let runs: Vec<String> = runs_of_equal_counts(&per_bar).iter().map(BarRun::in_words).collect();
    format!("{}, by bar {}", count(total), runs.join(" "))
}

fn notes_per_bar(bars_in_order: impl Iterator<Item = u64>) -> Vec<(u64, usize)> {
    let mut per_bar: Vec<(u64, usize)> = Vec::new();
    for in_bar in bars_in_order {
        match per_bar.last_mut() {
            Some((last, count)) if *last == in_bar => *count += 1,
            _ => per_bar.push((in_bar, 1)),
        }
    }
    per_bar
}

struct BarRun {
    first: u64,
    last: u64,
    notes_in_each: usize,
}

impl BarRun {
    fn takes(&self, bar: u64, notes: usize) -> bool {
        self.last + 1 == bar && self.notes_in_each == notes
    }

    fn in_words(&self) -> String {
        let BarRun { first, last, notes_in_each } = self;
        if first == last { format!("{first}:{notes_in_each}") } else { format!("{first}-{last}:{notes_in_each}") }
    }
}

fn runs_of_equal_counts(per_bar: &[(u64, usize)]) -> Vec<BarRun> {
    let mut runs: Vec<BarRun> = Vec::new();
    for &(bar, notes) in per_bar {
        match runs.last_mut() {
            Some(run) if run.takes(bar, notes) => run.last = bar,
            _ => runs.push(BarRun { first: bar, last: bar, notes_in_each: notes }),
        }
    }
    runs
}

const TRACKS_HEADING: &str = "Tracks, in order, each with how many notes start in each bar (as bar:notes, or first-last:notes \
                              for bars in a row that each have that many; a bar not listed has none):\n";

const VOLUME_AT_REST_PERCENT: u8 = 100;

fn how_it_is_heard(track: &Track, any_soloed: bool) -> [Option<String>; 4] {
    let silenced_by_a_solo = any_soloed && !track.soloed && !track.muted;
    let percent = track.volume_percent();
    [
        track.muted.then(|| if track.soloed { "muted, so silent though soloed".to_string() } else { "muted".to_string() }),
        (track.soloed && !track.muted).then(|| "soloed".to_string()),
        silenced_by_a_solo.then(|| "silent while another track is soloed".to_string()),
        (percent != VOLUME_AT_REST_PERCENT).then(|| format!("volume {percent}%")),
    ]
}

fn how_it_is_shown(track: &Track) -> [Option<String>; 2] {
    [
        (!track.shown_on_others).then(|| "its notes are not drawn behind other tracks".to_string()),
        (!track.shows_others).then(|| "other tracks' notes are not drawn behind it".to_string()),
    ]
}

pub(crate) fn quoted_name(name: &str) -> String {
    let quoted = serde_json::to_string(name).expect("a name is plain text");
    quoted.replace('<', "\\u003c").replace('>', "\\u003e")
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

pub(crate) fn quoted(names: &[String]) -> String {
    names.iter().map(|name| format!("\"{name}\"")).collect::<Vec<_>>().join(", ")
}

pub(crate) fn bars_long(length_bars: u32) -> String {
    match length_bars {
        1 => "1 bar".to_string(),
        many => format!("{many} bars"),
    }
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
            // What the track plays, where it is not the synth: a kit with the words its hits are written with.
            let sound = match track.sound.told_as() {
                None => String::new(),
                Some(_) => format!(" ({})", sound_in_words(track.sound)),
            };
            text.push_str(&format!("Track {}{sound}{scope}: {}\n", quoted_name(&track.name), count(on_track.len())));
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
        let extent = match (notes.first(), notes.iter().map(|n| n.start_tick.saturating_add(n.duration_ticks)).max()) {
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

    /// The tracks in order, what each plays and how many notes it has in
    /// each bar, with the one `showing` in the app named (if it is one of
    /// them): what the model is told so that it can find its way without
    /// reading every bar.
    pub(crate) fn tracks_in_words(&self, showing: Option<TrackId>) -> String {
        let notes = self.timeline_notes();
        let any_soloed = self.tracks.iter().any(|t| t.soloed);
        let mut text = TRACKS_HEADING.to_string();
        for track in &self.tracks {
            text.push_str(&self.track_line(track, &notes, any_soloed));
        }
        text.push_str(&self.what_holds_for_every_track(any_soloed, showing));
        text
    }

    fn track_line(&self, track: &Track, notes: &[TimelineNote], any_soloed: bool) -> String {
        let bar = self.time_signature.ticks_per_bar();
        let counts = bar_counts(notes.iter().filter(|n| n.track == track.id).map(|n| n.start_tick / bar + 1));
        let not_at_rest: Vec<String> = how_it_is_heard(track, any_soloed).into_iter().chain(how_it_is_shown(track)).flatten().collect();
        let not_at_rest = if not_at_rest.is_empty() { String::new() } else { format!("; {}", not_at_rest.join(", ")) };
        format!("{} ({}{not_at_rest}): {counts}\n", quoted_name(&track.name), sound_in_words(track.sound))
    }

    fn what_holds_for_every_track(&self, any_soloed: bool, showing: Option<TrackId>) -> String {
        let mut text = String::new();
        if any_soloed {
            text.push_str("While a track is soloed, only soloed tracks are heard.\n");
        }
        if !self.others_shown() {
            text.push_str("No track's notes are drawn behind another's: the user has that turned off for all tracks.\n");
        }
        if let Some(track) = self.tracks.iter().find(|t| Some(t.id) == showing) {
            text.push_str(&format!("The user is looking at {}.\n", quoted_name(&track.name)));
        }
        text
    }

    fn note_line(&self, note: &TimelineNote) -> String {
        // A kit's hit is the pad it is on. (One on no pad, which only a file made by hand could hold, is its pitch.)
        let pad = Pad::at_pitch(note.pitch).filter(|_| note.sound.is_kit());
        format!(
            "{} {} {} v{}\n",
            self.position_at(note.start_tick),
            pad.map_or_else(|| pitch_name(note.pitch), pad_word),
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

/// The pitch a hit on the pad `text` names is written as.
fn parse_pad(text: &str) -> Result<u8, String> {
    pad_called(text).map(Pad::pitch).ok_or_else(|| {
        format!(
            "`{text}` is not a pad of the drum kit. On a drum track, write the pad that is hit in place of a pitch: {}",
            pad_words()
        )
    })
}

/// The pitch `text` names (`C3`, `F#4`, `Bb2`), or what is wrong with it, in words for the model.
fn parse_pitch(text: &str) -> Result<u8, String> {
    let problem = || {
        if pad_called(text).is_some() {
            return format!("`{text}` is a pad of the drum kit, and this is not a drum track: write a note name such as C3");
        }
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
             or a tick count from 1 to {MAX_TICKS} such as `420tk`"
        )
    };
    let lower = text.to_ascii_lowercase();
    if let Some(ticks) = lower.strip_suffix("tk") {
        return ticks.parse().ok().filter(|t| (1..=MAX_TICKS).contains(t)).ok_or_else(problem);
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
        self.parse_notes_for(text, Sound::Synth)
    }

    /// As `parse_notes`, for a track that plays `sound`: on a drum kit's
    /// the lines name pads (`5.1.000 kick 1/16 v96`), not pitches.
    pub fn parse_notes_for(&self, text: &str, sound: Sound) -> Result<Vec<Note>, NotesError> {
        let mut notes = Vec::new();
        let mut bad = Vec::new();
        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            match self.parse_note(line, sound) {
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

    /// One line as a note of a track that plays `sound`, or what is wrong with it, in words for the model.
    fn parse_note(&self, line: &str, sound: Sound) -> Result<Note, String> {
        let mut parts: Vec<&str> = line.split_whitespace().collect();
        // Two words where the pitch goes ("closed hat") are a pad's name written apart, or meant as one:
        // taken as one part, so that it is read as a pad, or refused as one and not as a line with a part too many.
        let two_words = if parts.len() == 5 { format!("{}-{}", parts[1], parts[2]) } else { String::new() };
        if parts.len() == 5 && (sound.is_kit() || pad_called(&two_words).is_some()) {
            parts.splice(1..3, [two_words.as_str()]);
        }
        let [position, pitch, length, velocity] = parts[..] else {
            return Err(format!(
                "expected 4 parts (position pitch length velocity), found {}",
                parts.len()
            ));
        };
        Ok(Note {
            start_tick: self.parse_position(position)?,
            pitch: if sound.is_kit() { parse_pad(pitch)? } else { parse_pitch(pitch)? },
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

#[cfg(test)]
mod tests {
    use super::bar_counts;
    use crate::{Clip, Note, PPQ, Project, Sound, TimeSignature, TrackId, TrackSetting};

    const BAR: u64 = 4 * PPQ;
    const C4: u8 = 60;

    const TRACKS_HEADING: &str = "Tracks, in order, each with how many notes start in each bar (as bar:notes, or \
                                  first-last:notes for bars in a row that each have that many; a bar not listed has none):\n";

    fn counted(bars: &[u64]) -> String {
        bar_counts(bars.iter().copied())
    }

    fn one_track_named(name: &str) -> Project {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        project.add_track(name);
        project
    }

    #[test]
    fn a_track_with_no_notes_counts_none() {
        assert_eq!(counted(&[]), "no notes");
    }

    #[test]
    fn one_note_is_counted_in_the_singular() {
        assert_eq!(counted(&[2]), "1 note, by bar 2:1");
    }

    #[test]
    fn notes_are_counted_bar_by_bar_and_a_bar_not_listed_has_none() {
        assert_eq!(counted(&[1, 1, 3]), "3 notes, by bar 1:2 3:1");
    }

    #[test]
    fn bars_in_a_row_with_the_same_count_are_said_once() {
        assert_eq!(counted(&[1, 2, 3, 4, 4]), "5 notes, by bar 1-3:1 4:2");
        assert_eq!(counted(&[1, 2, 2, 3]), "4 notes, by bar 1:1 2:2 3:1");
    }

    #[test]
    fn bars_with_the_same_count_and_a_gap_between_are_said_apart() {
        assert_eq!(counted(&[1, 3]), "2 notes, by bar 1:1 3:1");
    }

    #[test]
    fn a_track_at_rest_is_told_by_its_sound_and_counts_alone() {
        let project = one_track_named("Synth");

        assert_eq!(project.tracks_in_words(None), format!("{TRACKS_HEADING}\"Synth\" (a synth): no notes\n"));
    }

    #[test]
    fn every_way_a_track_is_heard_and_shown_is_told_and_then_what_holds_for_all() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let clip = project.add_clip(Clip::midi(4 * BAR, vec![Note::new(C4, 0, PPQ, 100), Note::new(C4, 2 * BAR, PPQ, 100)]));
        let synth = project.add_track("Synth");
        project.place_clip(synth, clip, 0);
        let bass = project.add_track("Bass");
        let lead = project.add_track("Lead");
        let drums = project.add_track_playing("Drums", Sound::DrumKit);
        let keys = project.add_track("Keys");
        let settings = [
            (bass, TrackSetting::Muted(true)),
            (bass, TrackSetting::Volume(0.6)),
            (lead, TrackSetting::Soloed(true)),
            (drums, TrackSetting::Muted(true)),
            (drums, TrackSetting::Soloed(true)),
            (keys, TrackSetting::ShownOnOthers(false)),
            (keys, TrackSetting::ShowsOthers(false)),
        ];
        for (track, setting) in settings {
            project.set_track_setting(track, setting).unwrap();
        }
        project.set_others_shown(false);

        assert_eq!(
            project.tracks_in_words(Some(lead)),
            format!(
                "{TRACKS_HEADING}\
                 \"Synth\" (a synth; silent while another track is soloed): 2 notes, by bar 1:1 3:1\n\
                 \"Bass\" (a synth; muted, volume 60%): no notes\n\
                 \"Lead\" (a synth; soloed): no notes\n\
                 \"Drums\" (a drum kit: kick, snare, clap, low-tom, mid-tom, high-tom, closed-hat, open-hat; muted, so silent \
                 though soloed): no notes\n\
                 \"Keys\" (a synth; silent while another track is soloed, its notes are not drawn behind other tracks, other \
                 tracks' notes are not drawn behind it): no notes\n\
                 While a track is soloed, only soloed tracks are heard.\n\
                 No track's notes are drawn behind another's: the user has that turned off for all tracks.\n\
                 The user is looking at \"Lead\".\n"
            )
        );
    }

    #[test]
    fn a_track_shown_that_is_not_in_the_project_is_not_named() {
        let project = one_track_named("Synth");

        assert_eq!(project.tracks_in_words(Some(TrackId(999))), project.tracks_in_words(None));
    }
}
