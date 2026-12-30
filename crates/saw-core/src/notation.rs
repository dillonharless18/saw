use std::collections::HashSet;
use std::fmt;
use std::ops::{Range, RangeInclusive};

use crate::Lyric;
use crate::claudes_curves::{curve_in_words, named_curve_in_words, send_curve_name};
use crate::commands::{seconds_words, span_words};
use crate::repeats::reaches_into;

use crate::{Bus, Clip, ClipOnTimeline, Send, ClipId, Curve, WholeSetting, Cycling, Key, MASTER_AT_REST, MissingAudio, Metronome, CountInSwitch, MAX_TICKS, Note, NoteRef, PADS, PPQ, Pad, Pan, PaneWidths, PluginRef, Position, SONG_MAP_HEIGHT_AS_BUILT, Project, RepeatsHeard, Sound, Strip, TimeSignature, TimelineNote, ToolbarItem, Track, TrackId, TrackJoins, TrackKind, sound_settings_differing};

const LEGEND: &str = "Each note line: bar.beat.tick pitch length velocity. \
Bars and beats count from 1; tick is ticks into the beat (960 per quarter note). \
C4 is MIDI note 60. Length is a note value (1/8, dotted 1/8., triplet 1/8t) or exact ticks (420tk). \
On a drum kit's track the pad that is hit stands in place of the pitch (kick, closed-hat), and the length changes nothing. \
A note sung to words ends with its lyric in double quotes (\"twin-\"), a quote or backslash inside it escaped with a backslash; a note with none has no quotes.";

pub const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const NOTE_VALUES: [u64; 7] = [1, 2, 4, 8, 16, 32, 64];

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

impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{:03}", self.bar, self.beat, self.tick)
    }
}

pub(crate) fn pads_with_pitches() -> String {
    let named = PADS.map(|pad| format!("{} {}", pad.name(), pitch_name(pad.pitch())));
    named.join(", ")
}

pub(crate) fn pad_word(pad: Pad) -> String {
    pad.name().replace(' ', "-")
}

pub(crate) fn pad_words() -> String {
    PADS.map(pad_word).join(", ")
}

pub(crate) fn pad_called(word: &str) -> Option<Pad> {
    let wanted = word.to_ascii_lowercase().replace('_', "-");
    PADS.into_iter().find(|pad| pad_word(*pad) == wanted)
}

const HOW_ONE_NOTE_AT_A_TIME_PLAYS: &str = "plays one note at a time and glides into a note that starts before the one before it ends";

fn sound_in_words(sound: Sound) -> String {
    match sound.told_as() {
        None => "a synth".to_string(),
        Some(what) if sound.is_kit() => format!("{what}: {}", pad_words()),
        Some(what) if sound.plays_one_note_at_a_time() => format!("{what} that {HOW_ONE_NOTE_AT_A_TIME_PLAYS}"),
        Some(what) => what.to_string(),
    }
}

pub(crate) const AN_AUDIO_TRACK: &str = "an audio track";

fn marked_if_audio(track: &Track) -> String {
    if track.takes_notes() { String::new() } else { format!(" ({AN_AUDIO_TRACK})") }
}

fn kind_in_words(kind: TrackKind, holds_clips: bool) -> String {
    match kind {
        TrackKind::Instrument(sound) => sound_in_words(sound),
        TrackKind::Audio if holds_clips => format!("{AN_AUDIO_TRACK}: it holds no notes"),
        TrackKind::Audio => format!("{AN_AUDIO_TRACK}: it holds no notes and stays empty until audio is imported"),
    }
}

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
        format!("{}:{}", bar_span(self.first, self.last), self.notes_in_each)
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

fn bar_span(first: u64, last: u64) -> String {
    if first == last { format!("{first}") } else { format!("{first}-{last}") }
}

fn bars_covered(span: &Range<u64>, ticks_per_bar: u64) -> (u64, u64) {
    (span.start / ticks_per_bar + 1, (span.end - 1) / ticks_per_bar + 1)
}

fn clip_bars_in_words(span: &Range<u64>, ticks_per_bar: u64) -> String {
    match bars_covered(span, ticks_per_bar) {
        (first, last) if first == last => format!("bar {first}"),
        (first, last) => format!("bars {}", bar_span(first, last)),
    }
}

#[derive(Debug, Clone, PartialEq)]
struct HeardClip<'a> {
    name: &'a str,
    heard: Range<u64>,
    repeats: Range<u64>,
    sound: ClipSound,
    edges: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum ClipSound {
    Notes,
    Audio,
    AudioMissing,
}

fn sound_of(clip: &Clip, missing: &MissingAudio) -> ClipSound {
    match clip.is_audio() {
        false => ClipSound::Notes,
        true if missing.silences(clip) => ClipSound::AudioMissing,
        true => ClipSound::Audio,
    }
}

const ITS_FILE_IS_MISSING: &str = ": its file is missing, so it is silent";

fn said_of_missing_audio(said_of_the_clip: String) -> String {
    format!("audio {said_of_the_clip}{ITS_FILE_IS_MISSING}")
}

fn said_of_audio(said_of_the_clip: String) -> String {
    format!("audio {said_of_the_clip} (you cannot hear or read audio)")
}

fn covered_bars(span: &Range<u64>, ticks_per_bar: u64) -> String {
    let (first, last) = bars_covered(span, ticks_per_bar);
    bars(first as u32, last as u32)
}

impl HeardClip<'_> {
    fn reaches_into(&self, read: &Range<u64>) -> bool {
        [&self.heard, &self.repeats].into_iter().any(|span| reaches_into(span, read))
    }
}

fn clip_in_words(clip: &HeardClip, ticks_per_bar: u64) -> String {
    match clip.sound {
        ClipSound::Audio => said_of_audio(format!("clip {} plays {}", quoted_name(clip.name), audio_bars(clip, ticks_per_bar))),
        ClipSound::AudioMissing => said_of_missing_audio(format!("clip {}, {}", quoted_name(clip.name), audio_bars(clip, ticks_per_bar))),
        ClipSound::Notes => format!("{} {}{}", quoted_name(clip.name), clip_bars_in_words(&clip.heard, ticks_per_bar), repeated_in(&clip.repeats, ticks_per_bar)),
    }
}

fn audio_bars(clip: &HeardClip, ticks_per_bar: u64) -> String {
    covered_bars(&clip.heard, ticks_per_bar) + &audio_repeated_in(&clip.repeats, ticks_per_bar) + &clip.edges
}

impl Project {
    fn edges_said(&self, joins: &TrackJoins, on: &ClipOnTimeline) -> String {
        let Some(source) = on.clip.audio_source() else { return String::new() };
        let over = |frames: u64| format!("over {}", seconds_words(frames, source.rate));
        let fades = match (source.fades.in_frames, source.fades.out_frames) {
            (0, 0) => String::new(),
            (fade_in, 0) => format!(", fading in {}", over(fade_in)),
            (0, fade_out) => format!(", fading out {}", over(fade_out)),
            (fade_in, fade_out) => format!(", fading in {} and out {}", over(fade_in), over(fade_out)),
        };
        let crossfade = match joins.join_after(on.placement) {
            Some(join) if join.heard_frames > 0 => format!(", crossfading into {} {}", quoted_name(&join.next_name), over(join.heard_frames)),
            _ => String::new(),
        };
        fades + &crossfade
    }
}

fn audio_repeated_in(repeats: &Range<u64>, ticks_per_bar: u64) -> String {
    if repeats.is_empty() { String::new() } else { format!(", repeated in {}", covered_bars(repeats, ticks_per_bar)) }
}

fn repeated_in(repeats: &Range<u64>, ticks_per_bar: u64) -> String {
    if repeats.is_empty() { String::new() } else { format!(", repeated in {}", clip_bars_in_words(repeats, ticks_per_bar)) }
}

fn clips_in_words(clips: &[HeardClip], ticks_per_bar: u64, project_ticks: u64) -> String {
    match clips {
        [] => "no clips".to_string(),
        [only] if only.sound == ClipSound::Notes && only.heard == (0..project_ticks) => format!("one clip, {} every bar", quoted_name(only.name)),
        [only] => format!("one clip, {}", clip_in_words(only, ticks_per_bar)),
        many => format!(
            "{} clips, {}",
            many.len(),
            many.iter().map(|clip| clip_in_words(clip, ticks_per_bar)).collect::<Vec<_>>().join(", ")
        ),
    }
}

const TRACKS_HEADING: &str = "Tracks, in order, each with its clips and then how many notes start in each bar. A track's notes \
                              are only ever in its clips, and each clip is given by its name and the bars it covers \
                              (first-last, or one bar alone); clip names may repeat. Notes are counted as bar:notes, \
                              or first-last:notes for bars in a row that each have that many; a bar not listed has none:\n";

const VOLUME_AT_REST_PERCENT: u8 = 100;

fn effect_said(effect: &PluginRef, on: bool) -> String {
    let named = quoted_name(&effect.id);
    if on { named } else { format!("{named} (switched off)") }
}

fn heard_through(strip: &Strip) -> Option<String> {
    let named: Vec<String> = strip.effects_switched().map(|(effect, on)| effect_said(effect, on)).collect();
    match named.as_slice() {
        [] => None,
        [one] => Some(format!("heard through the effect {one}")),
        many => Some(format!("heard through the effects {}", many.join(" then "))),
    }
}

fn plays_the_plugin(plugin: &PluginRef) -> String {
    let on_its_sound = plugin.sound_name().map(|sound| format!(" on its sound {}", quoted_name(&sound))).unwrap_or_default();
    format!("plays the plugin {}{on_its_sound} in place of its built-in sound", quoted_name(&plugin.id))
}

fn sound_settings_said(track: &Track) -> Option<String> {
    let sound = track.sound()?;
    let tweaked = track.settings_tweaked?;
    let whose = format!("{}'s", sound.track_name());
    let differing = sound_settings_differing(&sound.default_settings()?, &tweaked);
    let said: Vec<String> = differing.iter().map(|differs| differs.beside(&whose)).collect();
    Some(format!("sound settings changed from {whose}: {}", said.join(" and ")))
}

fn how_it_plays(track: &Track) -> [Option<String>; 4] {
    [
        track.instrument.as_ref().map(plays_the_plugin),
        sound_settings_said(track),
        heard_through(&track.strip),
        track.sound().is_some_and(Sound::plays_one_note_at_a_time).then(|| format!("glide {} ms", track.glide_time.ms())),
    ]
}

fn muted_or_soloed(strip: &Strip) -> [Option<String>; 2] {
    [
        strip.muted.then(|| if strip.soloed { "muted, so silent though soloed".to_string() } else { "muted".to_string() }),
        (strip.soloed && !strip.muted).then(|| "soloed".to_string()),
    ]
}

fn levels_said(strip: &Strip) -> [Option<String>; 2] {
    let percent = strip.volume_percent();
    [
        (percent != VOLUME_AT_REST_PERCENT).then(|| format!("volume {percent}%")),
        (strip.pan != Pan::CENTRE).then(|| format!("pan {}", strip.pan.in_words())),
    ]
}

fn how_it_is_heard(track: &Track, solos: Solos) -> [Option<String>; 5] {
    let silenced_by_a_solo = solos.any && !track.strip.soloed && !solos.its_bus && !track.strip.muted;
    let [muted, soloed] = muted_or_soloed(&track.strip);
    let [volume, pan] = levels_said(&track.strip);
    [muted, soloed, silenced_by_a_solo.then(|| "silent while another track is soloed".to_string()), volume, pan]
}

fn bus_said(bus: &Bus, kept_heard: bool, sends: Vec<String>) -> String {
    let [muted, soloed] = muted_or_soloed(&bus.strip);
    let kept = kept_heard.then(|| "kept heard by a soloed track".to_string());
    let [volume, pan] = levels_said(&bus.strip);
    let said: Vec<String> = [muted, soloed, kept, volume, pan, heard_through(&bus.strip)].into_iter().flatten().chain(sends).collect();
    if said.is_empty() { String::new() } else { format!(" ({})", said.join(", ")) }
}

const BUSES_HEADING: &str = "Buses, which each go to Master, with the tracks that go to them:\n";

fn how_it_is_shown(track: &Track) -> [Option<String>; 2] {
    [
        (!track.shown_on_others).then(|| "its notes are not drawn behind other tracks".to_string()),
        (!track.shows_others).then(|| "other tracks' notes are not drawn behind it".to_string()),
    ]
}

#[derive(Clone, Copy)]
struct Solos {
    any: bool,
    its_bus: bool,
}

fn said_of(track: &Track, solos: Solos, out_to: Option<String>, sends_and_curves: Vec<String>) -> String {
    let said: Vec<String> = how_it_plays(track)
        .into_iter()
        .chain(how_it_is_heard(track, solos))
        .chain([out_to])
        .chain(sends_and_curves.into_iter().map(Some))
        .chain(how_it_is_shown(track))
        .flatten()
        .collect();
    if said.is_empty() { String::new() } else { format!("; {}", said.join(", ")) }
}

fn track_heading(track: &Track, scope: &str, notes: usize) -> String {
    let sound = match track.kind {
        TrackKind::Instrument(sound) if sound.told_as().is_none() => String::new(),
        TrackKind::Instrument(sound) => format!(" ({})", sound_in_words(sound)),
        TrackKind::Audio => format!(" ({AN_AUDIO_TRACK})"),
    };
    format!("Track {}{sound}{scope}: {}\n", quoted_name(&track.name), count(notes))
}

fn when_the_cycle_is_off(cycling: Cycling) -> &'static str {
    match cycling {
        Cycling::On => "",
        Cycling::Off => ", turned off, so play runs from the playhead to the end of the project",
    }
}

fn when_the_metronome_is_on(metronome: Metronome) -> &'static str {
    match metronome {
        Metronome::On => " The metronome is on: it clicks while the transport runs.",
        Metronome::Off => "",
    }
}

fn when_the_count_in_is_off(count_in: CountInSwitch) -> &'static str {
    match count_in {
        CountInSwitch::On => "",
        CountInSwitch::Off => " The count-in is off: a recording started from stopped begins at once.",
    }
}

fn when_snap_is_on(record_snap: bool) -> &'static str {
    if record_snap { " Snap is on: each pass recorded lands its notes' starts on the Grid step." } else { "" }
}

fn toolbar_hidden_unless_none(hidden: &[ToolbarItem]) -> String {
    if hidden.is_empty() {
        return String::new();
    }
    let names: Vec<&str> = hidden.iter().map(|item| item.name()).collect();
    format!(" The toolbar leaves out: {}.", names.join(", "))
}

fn pane_widths_unless_as_built(widths: PaneWidths) -> String {
    if widths == PaneWidths::DEFAULT {
        return String::new();
    }
    format!(" The track list is {} pixels wide and the chat {}.", widths.track_list, widths.chat)
}

fn song_map_height_unless_as_built(height: u16) -> String {
    if height == SONG_MAP_HEIGHT_AS_BUILT {
        return String::new();
    }
    format!(" The song map is at most {height} pixels tall.")
}

fn beat_unless_a_quarter(ts: TimeSignature) -> String {
    match ts.denominator {
        4 => String::new(),
        other => format!(
            " (a beat is {}, {} ticks; the tempo still counts quarter notes a minute)",
            beat_name(other),
            ts.ticks_per_beat()
        ),
    }
}

fn key_in_words(key: Option<Key>) -> String {
    match key {
        Some(key) => format!("Key: {}.", key.described()),
        None => "No key is set.".to_string(),
    }
}

pub(crate) fn kept_on_one_line_inside_the_context(text: &str) -> String {
    text.chars().map(escaped_inside_the_context).collect()
}

fn escaped_inside_the_context(c: char) -> String {
    match c {
        '\n' => "\\n".to_string(),
        '\r' => "\\r".to_string(),
        '\t' => "\\t".to_string(),
        '<' | '>' => by_its_code_point(c),
        c if c.is_control() => by_its_code_point(c),
        c => c.to_string(),
    }
}

fn by_its_code_point(c: char) -> String {
    format!("\\u{:04x}", c as u32)
}

pub(crate) fn capitalised(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

pub fn quoted_name(name: &str) -> String {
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

pub(crate) fn join_with_and(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [only] => only.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

pub(crate) fn quoted(names: &[String]) -> String {
    names.iter().map(|name| quoted_name(name)).collect::<Vec<_>>().join(", ")
}

pub(crate) fn no_track_named(name: &str, known: &[String]) -> String {
    match known {
        [] => format!("there is no track named {}. There are no tracks.", quoted_name(name)),
        _ => format!("there is no track named {}. The tracks are: {}.", quoted_name(name), quoted(known)),
    }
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

pub(crate) fn its_notes(notes: usize) -> String {
    format!("its {}", count(notes))
}

#[derive(Debug, PartialEq)]
pub(crate) struct SettingInWords {
    name: &'static str,
    value: String,
    unit: &'static str,
}

impl Key {
    pub(crate) fn in_words(&self) -> String {
        format!("{} {}", NOTE_NAMES[self.root() as usize], self.scale().name.to_lowercase())
    }

    pub fn described(&self) -> String {
        let notes: Vec<&str> = self.pitch_classes().iter().map(|class| NOTE_NAMES[*class as usize]).collect();
        format!("{} ({})", self.in_words(), notes.join(" "))
    }
}

pub(crate) type SettingsInWords = [SettingInWords; 7];

impl SettingInWords {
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
    pub(crate) fn settings_in_words(&self) -> SettingsInWords {
        [
            SettingInWords {
                name: "Time signature",
                value: format!("{}/{}", self.time_signature.numerator, self.time_signature.denominator),
                unit: "",
            },
            SettingInWords {
                name: "Length",
                value: self.length_bars.to_string(),
                unit: if self.length_bars == 1 { "bar" } else { "bars" },
            },
            SettingInWords {
                name: "Cycle",
                value: self.cycle_in_words(),
                unit: "",
            },
            SettingInWords {
                name: "Cycle",
                value: self.cycling.in_words().to_string(),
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
            SettingInWords {
                name: "Master volume",
                value: format!("{}%", self.master_volume()),
                unit: "",
            },
        ]
    }

    pub(crate) fn stretch_in_words(&self, ticks: &Range<u64>) -> String {
        let per_bar = self.time_signature.ticks_per_bar();
        if ticks.start.is_multiple_of(per_bar) && ticks.end.is_multiple_of(per_bar) {
            return span_words(&self.bars_of(ticks.clone()));
        }
        format!("the stretch from {} up to {}", self.position_at(ticks.start), self.position_at(ticks.end))
    }

    fn cycle_in_words(&self) -> String {
        let bar = self.time_signature.ticks_per_bar();
        let (start, end) = self.loop_range;
        let on_bar_lines = start % bar == 0 && end % bar == 0;
        if on_bar_lines {
            bars((start / bar) as u32 + 1, (end / bar) as u32)
        } else {
            format!("{} up to {}", self.position_at(start), self.position_at(end))
        }
    }

    pub fn position_at(&self, tick: u64) -> Position {
        let ts = self.time_signature;
        let in_bar = tick % ts.ticks_per_bar();
        Position {
            bar: (tick / ts.ticks_per_bar()) as u32 + 1,
            beat: (in_bar / ts.ticks_per_beat()) as u32 + 1,
            tick: in_bar % ts.ticks_per_beat(),
        }
    }

    pub(crate) fn bar_range(&self, start_bar: u32, end_bar: u32) -> Result<(u64, u64), RegionError> {
        if start_bar < 1 || end_bar < start_bar {
            return Err(RegionError::BadBarRange { start_bar, end_bar });
        }
        let bar = self.time_signature.ticks_per_bar();
        Ok(((start_bar as u64 - 1) * bar, end_bar as u64 * bar))
    }

    pub fn read_region(&self, start_bar: u32, end_bar: u32) -> Result<String, RegionError> {
        self.read_region_with(start_bar, end_bar, &MissingAudio::none())
    }

    pub fn read_region_with(&self, start_bar: u32, end_bar: u32, missing: &MissingAudio) -> Result<String, RegionError> {
        let (start_tick, end_tick) = self.bar_range(start_bar, end_bar)?;
        let ticks_read = start_tick..end_tick;
        let notes: Vec<TimelineNote> = self
            .timeline_notes()
            .into_iter()
            .filter(|n| ticks_read.contains(&n.start_tick))
            .collect();
        let repeats: Vec<RepeatsHeard> = self.tracks.iter().flat_map(|track| self.repeats_heard_within(track, &ticks_read)).collect();
        let bars_read = bars(start_bar, end_bar);
        let mut text = self.facts();
        text.push_str(&self.clips_by_track(&bars_read, ticks_read, missing));
        if notes.is_empty() && repeats.is_empty() {
            text.push_str(&format!("No notes start in {bars_read}.\n"));
        }
        text.push_str(&self.by_track(&notes, &format!(", {bars_read}")));
        text.push_str(&repeats_in_words(&repeats));
        Ok(text)
    }

    pub fn describe_selection(&self, selection: &[NoteRef]) -> String {
        self.facts() + &self.selection_in_words(selection)
    }

    pub fn selection_in_words(&self, selection: &[NoteRef]) -> String {
        let selected: HashSet<&NoteRef> = selection.iter().collect();
        let notes: Vec<TimelineNote> = self
            .timeline_notes()
            .into_iter()
            .filter(|n| selected.contains(&n.id))
            .collect();
        let (Some(first), Some(last)) = (notes.first(), notes.last()) else {
            return "Nothing is selected.\n".to_string();
        };
        let span = bars(self.position_at(first.start_tick).bar, self.position_at(last.start_tick).bar);
        format!("Selected: {}, {span}\n{}", count(notes.len()), self.by_track(&notes, ""))
    }

    pub fn describe_selected_clip(&self, clip: ClipId, missing: &MissingAudio) -> String {
        self.facts() + &self.selected_clip_words(clip, missing)
    }

    pub fn selected_clip_words(&self, clip: ClipId, missing: &MissingAudio) -> String {
        match self.selected_clip_in_words(clip, missing) {
            Some(words) => format!("Selected: {words}\n"),
            None => "Nothing is selected.\n".to_string(),
        }
    }

    fn selected_clip_in_words(&self, clip: ClipId, missing: &MissingAudio) -> Option<String> {
        let (track, on) = self
            .tracks
            .iter()
            .find_map(|track| Some((track, self.clips_on(track).into_iter().find(|on| on.placement.clip == clip)?)))?;
        let ticks_per_bar = self.time_signature.ticks_per_bar();
        let covered = covered_bars(&on.placement.ticks_played(on.clip.length_ticks), ticks_per_bar);
        let said = format!("clip {} on {}, {covered}", quoted_name(on.clip.name()), quoted_name(&track.name));
        let with_repeats = || said.clone() + &audio_repeated_in(&on.repeats_heard, ticks_per_bar) + &self.edges_said(&self.joins_on(track), &on);
        Some(match sound_of(on.clip, missing) {
            ClipSound::Audio => said_of_audio(with_repeats()),
            ClipSound::AudioMissing => said_of_missing_audio(with_repeats()),
            ClipSound::Notes => said,
        })
    }

    fn by_track(&self, notes: &[TimelineNote], scope: &str) -> String {
        let mut text = String::new();
        for track in &self.tracks {
            let on_track: Vec<&TimelineNote> = notes.iter().filter(|n| n.track == track.id).collect();
            if on_track.is_empty() {
                continue;
            }
            text.push_str(&track_heading(track, scope, on_track.len()));
            for note in on_track {
                text.push_str(&self.note_line(note));
            }
        }
        text
    }

    fn facts(&self) -> String {
        let ts = self.time_signature;
        format!(
            "{LEGEND}\nTempo {} bpm, time signature {}/{}{}. Cycle: {} up to {}{}. {} The project is {} long. {}{}{}{}{}{}{}{}\n",
            self.tempo_bpm,
            ts.numerator,
            ts.denominator,
            beat_unless_a_quarter(ts),
            self.position_at(self.loop_range.0),
            self.position_at(self.loop_range.1),
            when_the_cycle_is_off(self.cycling),
            self.where_notes_sound(),
            bars_long(self.length_bars),
            key_in_words(self.key),
            self.the_mix_unless_at_rest() + &self.master_curve_unless_none(),
            when_the_metronome_is_on(self.metronome),
            when_the_count_in_is_off(self.count_in),
            when_snap_is_on(self.record_snap),
            toolbar_hidden_unless_none(self.toolbar_hidden()),
            pane_widths_unless_as_built(self.pane_widths()),
            song_map_height_unless_as_built(self.song_map_height()),
        )
    }

    fn the_mix_unless_at_rest(&self) -> String {
        self.master_volume_unless_at_rest() + &self.master_effects_unless_none()
    }

    fn master_volume_unless_at_rest(&self) -> String {
        match self.master_volume() {
            MASTER_AT_REST => String::new(),
            turned_down => format!(" Master volume {turned_down}%."),
        }
    }

    fn master_effects_unless_none(&self) -> String {
        heard_through(&self.master).map_or_else(String::new, |said| format!(" Master {said}."))
    }

    fn where_notes_sound(&self) -> String {
        let notes = self.timeline_notes();
        let ends = notes.iter().map(|n| n.start_tick.saturating_add(n.duration_ticks));
        let (Some(first), Some(end)) = (notes.first(), ends.max()) else {
            return "The project has no notes.".to_string();
        };
        let last_tick_heard = end.min(self.length_ticks()).saturating_sub(1);
        format!(
            "Notes sound in {}.",
            bars(self.position_at(first.start_tick).bar, self.position_at(last_tick_heard).bar)
        )
    }

    pub fn overview(&self) -> String {
        self.overview_with(&MissingAudio::none())
    }

    pub fn overview_with(&self, missing: &MissingAudio) -> String {
        self.facts() + &self.tracks_in_words(None, missing)
    }

    pub(crate) fn tracks_in_words(&self, showing: Option<TrackId>, missing: &MissingAudio) -> String {
        let notes = self.timeline_notes();
        let any_soloed = self.any_soloed();
        let mut text = TRACKS_HEADING.to_string();
        for track in &self.tracks {
            text.push_str(&self.track_line(track, &notes, any_soloed, missing));
        }
        text.push_str(&self.buses_in_words());
        text.push_str(&self.what_holds_for_every_track(any_soloed, showing));
        text
    }

    fn track_line(&self, track: &Track, notes: &[TimelineNote], any_soloed: bool, missing: &MissingAudio) -> String {
        let bar = self.time_signature.ticks_per_bar();
        let counts = bar_counts(notes.iter().filter(|n| n.track == track.id).map(|n| n.start_tick / bar + 1));
        let solos = Solos { any: any_soloed, its_bus: self.bus_soloed(track.output) };
        let out_to = self.bus_of(track.output).map(|bus| format!("out to the bus {}", quoted_name(&bus.name)));
        let said_of_it = said_of(track, solos, out_to, [self.sends_said(&track.strip), self.curves_said(track)].concat());
        let clips = self.clips_of(track, self.whole_project(), missing);
        let kind = kind_in_words(track.kind, !track.placements.is_empty());
        format!("{} ({kind}{said_of_it}): {clips}; {counts}\n", quoted_name(&track.name))
    }

    fn buses_in_words(&self) -> String {
        if self.buses.is_empty() {
            return String::new();
        }
        let kept_heard = self.buses_kept_heard_by_a_solo();
        let lines: String = self
            .buses
            .iter()
            .map(|bus| format!("{}{}: {}\n", quoted_name(&bus.name), bus_said(bus, kept_heard.contains(&bus.id), self.sends_said(&bus.strip)), self.tracks_going_to_in_words(bus)))
            .collect();
        format!("{BUSES_HEADING}{lines}")
    }

    fn tracks_going_to_in_words(&self, bus: &Bus) -> String {
        let going: Vec<String> = self.tracks_going_to(bus.id).map(|t| quoted_name(&t.name)).collect();
        if going.is_empty() { "no track".to_string() } else { going.join(", ") }
    }

    fn sends_said(&self, strip: &Strip) -> Vec<String> {
        let sent: Vec<(&str, &Send)> = strip.sends.iter().filter_map(|send| Some((self.bus_with(send.bus)?.name.as_str(), send))).collect();
        let amounts: Vec<String> = sent.iter().map(|(bus, send)| format!("{}% to the bus {}", send.amount.percent(), quoted_name(bus))).collect();
        let curves = sent.iter().filter_map(|(bus, send)| named_curve_in_words(WholeSetting::Send, &send_curve_name(bus), &send.curve, |tick| self.position_at(tick).to_string()));
        let amounts_said = (!amounts.is_empty()).then(|| format!("sends {}", join_with_and(&amounts)));
        amounts_said.into_iter().chain(curves).collect()
    }

    fn curves_said(&self, track: &Track) -> Vec<String> {
        [(WholeSetting::Volume, &track.automation.volume), (WholeSetting::Pan, &track.automation.pan)]
            .into_iter()
            .filter_map(|(setting, curve)| self.curve_said(setting, curve))
            .collect()
    }

    fn curve_said(&self, setting: WholeSetting, curve: &Curve) -> Option<String> {
        curve_in_words(setting, curve, |tick| self.position_at(tick).to_string())
    }

    fn master_curve_unless_none(&self) -> String {
        self.curve_said(WholeSetting::MasterVolume, &self.master_volume_curve).map_or_else(String::new, |said| format!(" {}.", capitalised(&said)))
    }

    fn whole_project(&self) -> Range<u64> {
        0..self.length_ticks()
    }

    fn clips_of(&self, track: &Track, touching: Range<u64>, missing: &MissingAudio) -> String {
        let joins = self.joins_on(track);
        let clips: Vec<HeardClip> = self
            .clips_on(track)
            .into_iter()
            .map(|on| HeardClip {
                name: on.clip.name(),
                repeats: on.placement.repeats_heard(on.clip.length_ticks, self.length_ticks()),
                edges: self.edges_said(&joins, &on),
                heard: on.heard,
                sound: sound_of(on.clip, missing),
            })
            .filter(|clip| clip.reaches_into(&touching))
            .collect();
        clips_in_words(&clips, self.time_signature.ticks_per_bar(), self.length_ticks())
    }

    fn clips_by_track(&self, bars_read: &str, touching: Range<u64>, missing: &MissingAudio) -> String {
        let lines: String = self
            .tracks
            .iter()
            .map(|track| format!("{}{}: {}\n", quoted_name(&track.name), marked_if_audio(track), self.clips_of(track, touching.clone(), missing)))
            .collect();
        format!("Clips that reach into {bars_read}, each given whole, by track:\n{lines}")
    }

    fn what_holds_for_every_track(&self, any_soloed: bool, showing: Option<TrackId>) -> String {
        let mut text = String::new();
        if self.buses.iter().any(|bus| bus.strip.soloed) {
            text.push_str("While a track or bus is soloed, only soloed tracks and the tracks on a soloed bus are heard.\n");
        } else if any_soloed {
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
        format!(
            "{} {} {} v{}{}\n",
            self.position_at(note.start_tick),
            pad_hit_or_else_pitch(note),
            length_name(note.duration_ticks),
            note.velocity,
            lyric_unless_none(note.lyric)
        )
    }
}

fn lyric_unless_none(lyric: Lyric) -> String {
    if lyric.is_none() {
        return String::new();
    }
    let escaped: String = lyric.as_str().chars().map(|c| if matches!(c, '"' | '\\') { format!("\\{c}") } else { c.to_string() }).collect();
    format!(" \"{escaped}\"")
}

fn split_off_the_lyric(line: &str) -> Result<(&str, Lyric), String> {
    let Some((fields, quoted)) = line.split_once('"') else {
        return Ok((line, Lyric::NONE));
    };
    let mut text = String::new();
    let mut chars = quoted.chars();
    loop {
        match chars.next() {
            None => return Err(format!("the lyric `\"{quoted}` has no closing quote")),
            Some('"') => break,
            Some('\\') => match chars.next() {
                Some(c @ ('"' | '\\')) => text.push(c),
                _ => return Err("in a lyric a backslash only goes before a quote (\\\") or another backslash (\\\\)".to_string()),
            },
            Some(c) => text.push(c),
        }
    }
    let after = chars.as_str().trim();
    if !after.is_empty() {
        return Err(format!("nothing may come after the lyric's closing quote, and `{after}` does"));
    }
    let lyric = Lyric::new(&text).map_err(|refused| format!("lyric \"{text}\": {refused}"))?;
    Ok((fields, lyric))
}

fn repeats_in_words(repeats: &[RepeatsHeard]) -> String {
    if repeats.is_empty() {
        return String::new();
    }
    let lines: String = repeats.iter().map(|heard| format!("{heard}\n")).collect();
    format!("Repeats, each playing its clip's notes again, so their notes are not listed:\n{lines}")
}

pub(crate) fn pad_hit_or_else_pitch(note: &TimelineNote) -> String {
    let pad_hit = Pad::at_pitch(note.pitch).filter(|_| note.sound.is_kit());
    pad_hit.map_or_else(|| pitch_name(note.pitch), pad_word)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadLine {
    pub line: usize,
    pub text: String,
    pub problem: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotesError {
    pub lines: Vec<BadLine>,
}

impl fmt::Display for NotesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "could not read {} of the note lines. Each line must be: bar.beat.tick pitch length velocity, \
             for example `5.1.000 C3 1/8 v96`, then its lyric in double quotes if it is sung to one, as in `5.1.000 C3 1/8 v96 \"star\"`.",
            self.lines.len()
        )?;
        for bad in &self.lines {
            writeln!(f, "line {} `{}`: {}", bad.line, bad.text, bad.problem)?;
        }
        Ok(())
    }
}

impl std::error::Error for NotesError {}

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

fn parse_pad(text: &str) -> Result<u8, String> {
    pad_called(text).map(Pad::pitch).ok_or_else(|| {
        format!(
            "`{text}` is not a pad of the drum kit. On a drum track, write the pad that is hit in place of a pitch: {}",
            pad_words()
        )
    })
}

const OCTAVES_C_MINUS_1_TO_G9: RangeInclusive<i32> = -1..=9;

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
    let octave: i32 = octave.parse().ok().filter(|o| OCTAVES_C_MINUS_1_TO_G9.contains(o)).ok_or_else(problem)?;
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

pub(crate) fn lines_with_words(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.lines().enumerate().map(|(index, line)| (index + 1, line.trim())).filter(|(_, line)| !line.is_empty())
}

fn two_words_meant_as_a_pad(parts: &[&str], sound: Sound) -> Option<String> {
    let [_, first, second, _, _] = parts[..] else {
        return None;
    };
    pad_in_two_words(first, second, sound)
}

pub(crate) fn pad_in_two_words(first: &str, second: &str, sound: Sound) -> Option<String> {
    let joined = format!("{first}-{second}");
    (sound.is_kit() || pad_called(&joined).is_some()).then_some(joined)
}

pub(crate) fn pitch_or_pad(text: &str, sound: Sound) -> Result<u8, String> {
    if sound.is_kit() { parse_pad(text) } else { parse_pitch(text) }
}

pub(crate) fn pitch_in_words(pitch: u8, sound: Sound) -> String {
    Pad::at_pitch(pitch).filter(|_| sound.is_kit()).map_or_else(|| pitch_name(pitch), pad_word)
}

impl Project {
    pub fn parse_notes(&self, text: &str) -> Result<Vec<Note>, NotesError> {
        self.parse_notes_for(text, Sound::Synth)
    }

    pub fn parse_notes_for(&self, text: &str, sound: Sound) -> Result<Vec<Note>, NotesError> {
        let mut notes = Vec::new();
        let mut bad = Vec::new();
        for (line_number, line) in lines_with_words(text) {
            match self.parse_note(line, sound) {
                Ok(note) => notes.push(note),
                Err(problem) => bad.push(BadLine {
                    line: line_number,
                    text: line.to_string(),
                    problem,
                }),
            }
        }
        if bad.is_empty() { Ok(notes) } else { Err(NotesError { lines: bad }) }
    }

    fn parse_note(&self, line: &str, sound: Sound) -> Result<Note, String> {
        let (fields, lyric) = split_off_the_lyric(line)?;
        let mut parts: Vec<&str> = fields.split_whitespace().collect();
        let pad_written_apart = two_words_meant_as_a_pad(&parts, sound);
        if let Some(pad) = &pad_written_apart {
            parts.splice(1..3, [pad.as_str()]);
        }
        let [position, pitch, length, velocity] = parts[..] else {
            return Err(format!(
                "expected 4 parts (position pitch length velocity) before any lyric in quotes, found {}",
                parts.len()
            ));
        };
        Ok(Note {
            start_tick: self.parse_position(position)?,
            pitch: pitch_or_pad(pitch, sound)?,
            duration_ticks: parse_length(length)?,
            velocity: parse_velocity(velocity)?,
            lyric,
        })
    }

    pub(crate) fn parse_position(&self, text: &str) -> Result<u64, String> {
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
        self.tick_at(Position::new(bar as u32, beat as u32, tick)).map_err(|refused| format!("position `{text}`: {refused}"))
    }
}

#[cfg(test)]
mod tests {
    use super::{ClipSound, HeardClip, bar_counts, beat_name, clips_in_words, kept_on_one_line_inside_the_context, pad_called, two_words_meant_as_a_pad};
    use crate::{Clip, MissingAudio, Note, PPQ, Pad, Project, Sound, TimeSignature, TrackId, TrackSetting};

    const BAR: u64 = 4 * PPQ;
    const C4: u8 = 60;

    const TRACKS_HEADING: &str = "Tracks, in order, each with its clips and then how many notes start in each bar. A \
                                  track's notes are only ever in its clips, and each clip is given by its name and the bars \
                                  it covers (first-last, or one bar alone); clip names may repeat. Notes are counted as \
                                  bar:notes, or first-last:notes for bars in a row that each have that many; a bar not \
                                  listed has none:\n";
    const EIGHT_BARS: u64 = 8 * BAR;

    fn counted(bars: &[u64]) -> String {
        bar_counts(bars.iter().copied())
    }

    fn one_track_named(name: &str) -> Project {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        project.add_track(name);
        project
    }

    #[test]
    fn a_beat_is_named_by_its_note_value_and_one_with_no_name_as_a_fraction() {
        let named: Vec<String> = [2, 4, 8, 16, 32].into_iter().map(beat_name).collect();
        assert_eq!(named, ["a half note", "a quarter note", "an eighth note", "a sixteenth note", "a 1/32 note"]);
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

    fn named_clips(named: &[(&'static str, std::ops::Range<u64>)]) -> String {
        let clips: Vec<HeardClip> = named.iter().map(|(name, heard)| HeardClip { name, heard: heard.clone(), repeats: 0..0, sound: ClipSound::Notes, edges: String::new() }).collect();
        clips_in_words(&clips, BAR, EIGHT_BARS)
    }

    fn clips(spans: &[std::ops::Range<u64>]) -> String {
        named_clips(&spans.iter().map(|span| ("Synth", span.clone())).collect::<Vec<_>>())
    }

    fn one_clip(span: std::ops::Range<u64>) -> String {
        clips(&[span])
    }

    #[test]
    fn a_track_with_no_clips_says_so() {
        assert_eq!(clips(&[]), "no clips");
    }

    #[test]
    fn one_clip_over_the_whole_project_is_one_clip_every_bar() {
        assert_eq!(one_clip(0..EIGHT_BARS), "one clip, \"Synth\" every bar");
    }

    #[test]
    fn one_clip_that_misses_a_tick_of_the_project_is_given_by_its_bars() {
        assert_eq!(one_clip(1..EIGHT_BARS), "one clip, \"Synth\" bars 1-8");
        assert_eq!(one_clip(0..EIGHT_BARS - 1), "one clip, \"Synth\" bars 1-8");
    }

    #[test]
    fn clips_are_given_by_the_bars_each_covers_in_order() {
        assert_eq!(one_clip(2 * BAR..4 * BAR), "one clip, \"Synth\" bars 3-4");
        assert_eq!(clips(&[2 * BAR..4 * BAR, 6 * BAR..8 * BAR]), "2 clips, \"Synth\" bars 3-4, \"Synth\" bars 7-8");
        assert_eq!(clips(&[0..4 * BAR, 4 * BAR..8 * BAR]), "2 clips, \"Synth\" bars 1-4, \"Synth\" bars 5-8");
    }

    #[test]
    fn a_clip_off_the_bar_lines_covers_each_bar_it_reaches_into() {
        assert_eq!(one_clip(BAR + PPQ..2 * BAR + PPQ), "one clip, \"Synth\" bars 2-3");
    }

    #[test]
    fn a_clip_of_one_bar_is_given_by_that_bar_alone() {
        assert_eq!(one_clip(2 * BAR..3 * BAR), "one clip, \"Synth\" bar 3");
        assert_eq!(clips(&[0..BAR, 2 * BAR..3 * BAR]), "2 clips, \"Synth\" bar 1, \"Synth\" bar 3");
    }

    #[test]
    fn each_clip_is_given_by_its_own_name_before_its_bars() {
        assert_eq!(named_clips(&[("Verse", 4 * BAR..8 * BAR)]), "one clip, \"Verse\" bars 5-8");
        assert_eq!(
            named_clips(&[("Verse", 0..4 * BAR), ("Chorus", 4 * BAR..6 * BAR), ("Verse", 6 * BAR..8 * BAR)]),
            "3 clips, \"Verse\" bars 1-4, \"Chorus\" bars 5-6, \"Verse\" bars 7-8"
        );
        assert_eq!(named_clips(&[("Intro", 0..EIGHT_BARS)]), "one clip, \"Intro\" every bar");
    }

    #[test]
    fn a_line_break_a_carriage_return_and_a_tab_are_kept_on_one_line_by_their_short_escapes() {
        assert_eq!(kept_on_one_line_inside_the_context("a\nb\rc\td"), "a\\nb\\rc\\td");
    }

    #[test]
    fn the_angle_brackets_and_every_other_control_character_are_kept_inside_the_context_by_their_code_points() {
        assert_eq!(kept_on_one_line_inside_the_context("<b>"), "\\u003cb\\u003e");
        assert_eq!(kept_on_one_line_inside_the_context("\u{0}\u{7}\u{1b}\u{7f}\u{85}"), "\\u0000\\u0007\\u001b\\u007f\\u0085");
    }

    #[test]
    fn plain_text_quotes_and_letters_beyond_ascii_are_kept_as_they_are_inside_the_context() {
        assert_eq!(kept_on_one_line_inside_the_context("Bass \"Ré\" \\ 音"), "Bass \"Ré\" \\ 音");
    }

    #[test]
    fn a_clip_name_is_quoted_as_a_track_name_is() {
        assert_eq!(named_clips(&[("Say \"hi\" <b>", 0..BAR)]), "one clip, \"Say \\\"hi\\\" \\u003cb\\u003e\" bar 1");
    }

    #[test]
    fn a_track_at_rest_is_told_by_its_sound_and_counts_alone() {
        let project = one_track_named("Synth");

        assert_eq!(project.tracks_in_words(None, &MissingAudio::none()), format!("{TRACKS_HEADING}\"Synth\" (a synth): no clips; no notes\n"));
    }

    #[test]
    fn every_way_a_track_is_heard_and_shown_is_told_and_then_what_holds_for_all() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let clip = project.add_clip(Clip::midi(4 * BAR, vec![Note::new(C4, 0, PPQ, 100), Note::new(C4, 2 * BAR, PPQ, 100)]).named("Synth"));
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
            project.tracks_in_words(Some(lead), &MissingAudio::none()),
            format!(
                "{TRACKS_HEADING}\
                 \"Synth\" (a synth; silent while another track is soloed): one clip, \"Synth\" every bar; 2 notes, by bar 1:1 3:1\n\
                 \"Bass\" (a synth; muted, volume 60%): no clips; no notes\n\
                 \"Lead\" (a synth; soloed): no clips; no notes\n\
                 \"Drums\" (a drum kit: kick, rim, snare, clap, low-tom, mid-tom, high-tom, closed-hat, open-hat, crash, ride, china, splash, tambourine, cowbell, high-bongo, low-bongo, high-conga, low-conga, high-timbale, low-timbale, shaker, clave; muted, so silent \
                 though soloed): no clips; no notes\n\
                 \"Keys\" (a synth; silent while another track is soloed, its notes are not drawn behind other tracks, other \
                 tracks' notes are not drawn behind it): no clips; no notes\n\
                 While a track is soloed, only soloed tracks are heard.\n\
                 No track's notes are drawn behind another's: the user has that turned off for all tracks.\n\
                 The user is looking at \"Lead\".\n"
            )
        );
    }

    #[test]
    fn a_track_shown_that_is_not_in_the_project_is_not_named() {
        let project = one_track_named("Synth");

        assert_eq!(project.tracks_in_words(Some(TrackId(999)), &MissingAudio::none()), project.tracks_in_words(None, &MissingAudio::none()));
    }

    #[test]
    fn a_pad_is_found_by_its_words_joined_by_a_dash_or_an_underscore_in_any_case() {
        assert_eq!(pad_called("closed-hat"), Some(Pad::ClosedHat));
        assert_eq!(pad_called("Closed_Hat"), Some(Pad::ClosedHat));
        assert_eq!(pad_called("KICK"), Some(Pad::Kick));
        assert_eq!(pad_called("closed hat"), None);
        assert_eq!(pad_called("C2"), None);
    }

    #[test]
    fn two_words_where_the_pitch_goes_are_one_pad_on_a_drum_track_or_where_they_name_a_pad() {
        let parts = |pitch: &[&'static str]| [&["1.1.000"], pitch, &["1/16", "v100"]].concat();

        assert_eq!(two_words_meant_as_a_pad(&parts(&["floor", "tom"]), Sound::DrumKit), Some("floor-tom".to_string()));
        assert_eq!(two_words_meant_as_a_pad(&parts(&["closed", "hat"]), Sound::Synth), Some("closed-hat".to_string()));
        assert_eq!(two_words_meant_as_a_pad(&parts(&["C", "4"]), Sound::Synth), None);
        assert_eq!(two_words_meant_as_a_pad(&parts(&["kick"]), Sound::DrumKit), None);
    }
}
