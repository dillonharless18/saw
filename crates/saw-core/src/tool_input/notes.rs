use serde::{Deserialize, Serialize};

use crate::{SWING_PERCENTS, Transform, swing_step_names};
use crate::transform::within_the_operations_cap;
use crate::bars_and_beats::{AT_THE_BAR_LINE, STRAIGHT_AFTER_BAR};

use super::fields::{Fields, bar_number, refused_quoting, step_names, step_ticks, text, trimmed, whole, whole_in, yes_or_no};
use super::placeholders::each_read_for;

const MAX_BARS: i64 = 999;
const MAX_STEPS: i64 = 32_000;
const MAX_SEMITONES: i64 = 127;
const MIN_VELOCITY: i64 = 1;
const MAX_VELOCITY: i64 = 127;
const MAX_VELOCITY_CHANGE: i64 = MAX_VELOCITY - MIN_VELOCITY;
const MAX_PERCENT: i64 = MAX_VELOCITY * 100;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BarsAsked {
    pub start_bar: u32,
    pub end_bar: u32,
}

pub fn read_region(fields: Fields, said: &str) -> Result<BarsAsked, String> {
    match (fields.needed("start_bar", bar_number), fields.needed("end_bar", bar_number)) {
        (Some(start_bar), Some(end_bar)) => Ok(BarsAsked { start_bar, end_bar }),
        _ => Err(format!("INVALID_INPUT: start_bar and end_bar must be whole numbers from 1, got {said}")),
    }
}

pub const SUMMARY_EXAMPLE: &str = "A four-on-the-floor kick with off-beat hats, busier in bar 8.";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Summarised<Asked> {
    #[serde(flatten)]
    pub asked: Asked,
    pub summary: String,
}

fn summary_needs(tool: &str) -> String {
    format!(
        "INVALID_INPUT: {tool} needs summary: one or two sentences in plain words on what this changes in the music on the \
         track, for example \"{SUMMARY_EXAMPLE}\", never a count of notes."
    )
}

fn summarised<Asked>(tool: &str, fields: Fields, said: &str, asked: Result<Asked, String>) -> Result<Summarised<Asked>, String> {
    let asked = asked?;
    let summary = fields.named("summary").ok_or_else(|| refused_quoting(&summary_needs(tool), said))?;
    Ok(Summarised { asked, summary })
}

fn label(fields: Fields) -> Option<Option<String>> {
    fields.optional("variation", text).map(|label| label.map(trimmed))
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WriteAsked {
    pub track: String,
    pub start_bar: u32,
    pub end_bar: u32,
    pub notes: String,
    pub variation: Option<String>,
    pub extend: bool,
}

const WRITE_NOTES_NEEDS: &str = "INVALID_INPUT: write_notes needs track (its name), start_bar and end_bar (whole numbers from 1), \
notes (text, one note per line), variation (a short label, or empty for none) and extend (true or false).";

pub fn write_notes(fields: Fields, said: &str) -> Result<Summarised<WriteAsked>, String> {
    summarised("write_notes", fields, said, write_asked(fields).ok_or_else(|| refused_quoting(WRITE_NOTES_NEEDS, said)))
}

fn write_asked(fields: Fields) -> Option<WriteAsked> {
    Some(WriteAsked {
        track: fields.named("track")?,
        start_bar: fields.needed("start_bar", bar_number)?,
        end_bar: fields.needed("end_bar", bar_number)?,
        notes: fields.needed("notes", text)?.to_string(),
        variation: label(fields)?,
        extend: fields.yes_or_no_left_out_as_no("extend")?,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CopySource {
    Bars,
    Selection,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyAsked {
    pub source: CopySource,
    pub track: Option<String>,
    pub to_track: Option<String>,
    pub from_start_bar: u32,
    pub from_end_bar: u32,
    pub to_start_bar: u32,
    pub to_beat: u32,
    pub times: u32,
    pub variation: Option<String>,
    pub extend: bool,
    pub on_top: bool,
}

fn beat_or_bar_line(value: &serde_json::Value) -> Option<u32> {
    whole_in(value, i64::from(AT_THE_BAR_LINE), i64::from(u32::MAX)).map(|beat| beat as u32)
}

fn copy_bars_needs() -> String {
    format!(
        "INVALID_INPUT: copy_bars needs track (its name) with every_track false, or track \"\" with every_track true; from_start_bar, from_end_bar \
         and to_start_bar (whole numbers from 1), to_track (the track the copies go on, or \"\" for the same track), times (a whole number from 1 to {MAX_BARS}), variation (a \
         label, or empty for none), extend (true or false), on_top (true or false) and to_beat (the beat of \
         to_start_bar the first copy starts on, a whole number from 1, or 0 for the bar line), and source (\"bars\", or \
         \"selection\" for the notes selected)."
    )
}

const SELECTION_COPIES_NO_BARS: &str = "INVALID_INPUT: copy_bars with source \"selection\" copies the notes selected, not bars, so \
from_start_bar and from_end_bar are 0. To copy bars, give source \"bars\".";

const SELECTION_FROM_ITS_TRACK: &str = "INVALID_INPUT: copy_bars with source \"selection\" copies the notes selected on their \
one track, so every_track is false, with track \"\" or the selection's track.";

const EVERY_TRACK_STAYS_PUT: &str = "INVALID_INPUT: copy_bars with every_track true copies each track onto itself, so \
to_track is \"\". To copy one track's bars to another track, give track and to_track with every_track false.";

const SELECTION_GOES_ON_TOP: &str = "INVALID_INPUT: a copy of the selection is added on top of what is there, as paste is, so \
on_top is true. To replace what is there, clear those bars with write_notes in the same proposal first, then copy the \
selection on top.";

const STRAIGHT_AFTER_IS_ON_NO_BEAT: &str = "INVALID_INPUT: copy_bars with source \"selection\" and to_start_bar 0 puts the copy \
straight after the selection, so to_beat is 0. To start the copy on a beat, give its bar as to_start_bar too.";

fn copy_source(value: &serde_json::Value) -> Option<CopySource> {
    match text(value)? {
        "bars" => Some(CopySource::Bars),
        "selection" => Some(CopySource::Selection),
        _ => None,
    }
}

pub fn copy_bars(fields: Fields, said: &str) -> Result<Summarised<CopyAsked>, String> {
    let needs = || refused_quoting(&copy_bars_needs(), said);
    let asked = match fields.optional("source", copy_source) {
        Some(None | Some(CopySource::Bars)) => bars_breach(fields).map_or_else(|| copy_asked(fields).ok_or_else(needs), |breach| Err(refused_quoting(breach, said))),
        Some(Some(CopySource::Selection)) => selection_breach(fields).map_or_else(|| selection_copy_asked(fields).ok_or_else(needs), |breach| Err(refused_quoting(breach, said))),
        None => Err(needs()),
    };
    summarised("copy_bars", fields, said, asked)
}

fn bars_breach(fields: Fields) -> Option<&'static str> {
    (fields.yes_or_no_left_out_as_no("every_track") == Some(true) && fields.is_given("to_track")).then_some(EVERY_TRACK_STAYS_PUT)
}

fn selection_breach(fields: Fields) -> Option<&'static str> {
    if fields.is_given("from_start_bar") || fields.is_given("from_end_bar") {
        return Some(SELECTION_COPIES_NO_BARS);
    }
    if fields.yes_or_no_left_out_as_no("every_track") == Some(true) {
        return Some(SELECTION_FROM_ITS_TRACK);
    }
    if fields.needed("on_top", yes_or_no) == Some(false) {
        return Some(SELECTION_GOES_ON_TOP);
    }
    let on_a_beat = fields.optional("to_beat", beat_or_bar_line).flatten().is_some_and(|beat| beat != AT_THE_BAR_LINE);
    (fields.needed("to_start_bar", bar_or_straight_after) == Some(STRAIGHT_AFTER_BAR) && on_a_beat).then_some(STRAIGHT_AFTER_IS_ON_NO_BEAT)
}

fn bar_or_straight_after(value: &serde_json::Value) -> Option<u32> {
    whole_in(value, i64::from(STRAIGHT_AFTER_BAR), i64::from(u32::MAX)).map(|bar| bar as u32)
}

fn selection_copy_asked(fields: Fields) -> Option<CopyAsked> {
    let tracks = (fields.named_if_given("track")?, fields.named_if_given("to_track")?);
    copied_to(fields, CopySource::Selection, tracks, (0, 0), bar_or_straight_after)
}

fn track_unless_every_track(fields: Fields) -> Option<Option<String>> {
    let every_track = fields.yes_or_no_left_out_as_no("every_track")?;
    match (every_track, fields.is_given("track")) {
        (true, false) => Some(None),
        (false, true) => fields.named("track").map(Some),
        _ => None,
    }
}

fn copy_asked(fields: Fields) -> Option<CopyAsked> {
    let bars_copied = (fields.needed("from_start_bar", bar_number)?, fields.needed("from_end_bar", bar_number)?);
    let tracks = (track_unless_every_track(fields)?, fields.named_if_given("to_track")?);
    copied_to(fields, CopySource::Bars, tracks, bars_copied, bar_number)
}

fn copied_to(
    fields: Fields,
    source: CopySource,
    (track, to_track): (Option<String>, Option<String>),
    (from_start_bar, from_end_bar): (u32, u32),
    read_to_start_bar: fn(&serde_json::Value) -> Option<u32>,
) -> Option<CopyAsked> {
    Some(CopyAsked {
        source,
        track,
        to_track,
        from_start_bar,
        from_end_bar,
        to_start_bar: fields.needed("to_start_bar", read_to_start_bar)?,
        to_beat: fields.optional("to_beat", beat_or_bar_line)?.unwrap_or(AT_THE_BAR_LINE),
        times: fields.needed("times", |value| whole_in(value, 1, MAX_BARS))? as u32,
        variation: label(fields)?,
        extend: fields.yes_or_no_left_out_as_no("extend")?,
        on_top: fields.needed("on_top", yes_or_no)?,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum TransformAsked {
    Transpose { semitones: i32 },
    Quantise { step_ticks: u64 },
    Swing { step_ticks: u64, percent: u32 },
    SnapEnds { step_ticks: u64 },
    SetVelocity { velocity: u8 },
    ScaleVelocity { percent: u32 },
    ChangeVelocity { amount: i32 },
    Move { ticks: i64 },
    SetLength { ticks: u64 },
    ChangeLength { ticks: i64 },
    ScaleLength { percent: u32 },
    ShiftPad { pads: i32 },
}

impl From<TransformAsked> for Transform {
    fn from(asked: TransformAsked) -> Self {
        match asked {
            TransformAsked::Transpose { semitones } => Transform::Transpose { semitones },
            TransformAsked::Quantise { step_ticks } => Transform::Quantise { step_ticks },
            TransformAsked::Swing { step_ticks, percent } => Transform::Swing { step_ticks, percent },
            TransformAsked::SnapEnds { step_ticks } => Transform::SnapEnds { step_ticks },
            TransformAsked::SetVelocity { velocity } => Transform::SetVelocity { velocity },
            TransformAsked::ScaleVelocity { percent } => Transform::ScaleVelocity { percent },
            TransformAsked::ChangeVelocity { amount } => Transform::ChangeVelocity { amount },
            TransformAsked::Move { ticks } => Transform::Move { ticks },
            TransformAsked::SetLength { ticks } => Transform::SetLength { ticks },
            TransformAsked::ChangeLength { ticks } => Transform::ChangeLength { ticks },
            TransformAsked::ScaleLength { percent } => Transform::ScaleLength { percent },
            TransformAsked::ShiftPad { pads } => Transform::ShiftPad { pads },
        }
    }
}

pub(super) struct Operation {
    pub(super) name: &'static str,
    field_names: &'static [&'static str],
    values: fn() -> String,
    asked: fn(Fields) -> Option<TransformAsked>,
}

fn not_zero_at_most(most: i64) -> impl Fn(&serde_json::Value) -> Option<i64> {
    move |value| whole(value).filter(|number| *number != 0 && number.unsigned_abs() <= most.unsigned_abs())
}

fn percent(value: &serde_json::Value) -> Option<u32> {
    whole_in(value, 1, MAX_PERCENT).map(|percent| percent as u32)
}

fn steps_of(fields: Fields, count: impl Fn(&serde_json::Value) -> Option<i64>) -> Option<i64> {
    let ticks = fields.needed("step", step_ticks)?;
    fields.needed("count", count)?.checked_mul(i64::try_from(ticks).ok()?)
}

fn percent_values() -> String {
    "a whole number above 0".to_string()
}

pub(super) const OPERATIONS: [Operation; 12] = [
    Operation {
        name: "transpose",
        field_names: &["semitones"],
        values: || format!("a whole number, not 0, at most {MAX_SEMITONES} either way"),
        asked: |fields| Some(TransformAsked::Transpose { semitones: fields.needed("semitones", not_zero_at_most(MAX_SEMITONES))? as i32 }),
    },
    Operation {
        name: "quantise",
        field_names: &["step"],
        values: step_names,
        asked: |fields| Some(TransformAsked::Quantise { step_ticks: fields.needed("step", step_ticks)? }),
    },
    Operation {
        name: "swing",
        field_names: &["step", "percent"],
        values: || {
            format!(
                "step {}, percent a whole number from {} (straight) to {}",
                swing_step_names(),
                SWING_PERCENTS.start(),
                SWING_PERCENTS.end()
            )
        },
        asked: |fields| {
            Some(TransformAsked::Swing {
                step_ticks: fields.needed("step", step_ticks)?,
                percent: fields.needed("percent", |value| whole_in(value, 0, MAX_PERCENT))? as u32,
            })
        },
    },
    Operation {
        name: "snap_ends",
        field_names: &["step"],
        values: step_names,
        asked: |fields| Some(TransformAsked::SnapEnds { step_ticks: fields.needed("step", step_ticks)? }),
    },
    Operation {
        name: "set_velocity",
        field_names: &["velocity"],
        values: || format!("{MIN_VELOCITY} to {MAX_VELOCITY}"),
        asked: |fields| Some(TransformAsked::SetVelocity { velocity: fields.needed("velocity", |value| whole_in(value, MIN_VELOCITY, MAX_VELOCITY))? as u8 }),
    },
    Operation {
        name: "scale_velocity",
        field_names: &["percent"],
        values: percent_values,
        asked: |fields| Some(TransformAsked::ScaleVelocity { percent: fields.needed("percent", percent)? }),
    },
    Operation {
        name: "change_velocity",
        field_names: &["velocity"],
        values: || format!("a whole number, not 0, at most {MAX_VELOCITY_CHANGE} either way, negative for softer"),
        asked: |fields| Some(TransformAsked::ChangeVelocity { amount: fields.needed("velocity", not_zero_at_most(MAX_VELOCITY_CHANGE))? as i32 }),
    },
    Operation {
        name: "move",
        field_names: &["step", "count"],
        values: || "a whole number, not 0, negative for earlier".to_string(),
        asked: |fields| Some(TransformAsked::Move { ticks: steps_of(fields, not_zero_at_most(MAX_STEPS))? }),
    },
    Operation {
        name: "set_length",
        field_names: &["step", "count"],
        values: || "a whole number from 1".to_string(),
        asked: |fields| Some(TransformAsked::SetLength { ticks: steps_of(fields, |value| whole_in(value, 1, MAX_STEPS))? as u64 }),
    },
    Operation {
        name: "change_length",
        field_names: &["step", "count"],
        values: || "a whole number, not 0, negative for shorter".to_string(),
        asked: |fields| Some(TransformAsked::ChangeLength { ticks: steps_of(fields, not_zero_at_most(MAX_STEPS))? }),
    },
    Operation {
        name: "scale_length",
        field_names: &["percent"],
        values: percent_values,
        asked: |fields| Some(TransformAsked::ScaleLength { percent: fields.needed("percent", percent)? }),
    },
    Operation {
        name: "shift_pad",
        field_names: &["count"],
        values: || "a whole number, not 0, negative for down".to_string(),
        asked: |fields| Some(TransformAsked::ShiftPad { pads: fields.needed("count", not_zero_at_most(MAX_STEPS))? as i32 }),
    },
];

fn said_as_list(items: &[String]) -> String {
    match items.split_last() {
        Some((last, rest)) => format!("{}, or {last}", rest.join(", ")),
        None => String::new(),
    }
}

fn operations_said() -> String {
    let each: Vec<String> = OPERATIONS
        .iter()
        .map(|operation| format!("{} with {} ({})", operation.name, operation.field_names.join(" and "), (operation.values)()))
        .collect();
    said_as_list(&each)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "target", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum NotesTransformAsked {
    Selection { transforms: Vec<TransformAsked>, extend: bool },
    Bars { track: String, start_bar: u32, end_bar: u32, pitches: String, transforms: Vec<TransformAsked>, extend: bool },
}

fn transform_notes_needs() -> String {
    format!(
        "INVALID_INPUT: transform_notes needs target (\"selection\", or \"bars\" with track, start_bar and end_bar, \
         and pitches naming the pitches or pads to keep to, separated by commas, or \"\" for every pitch; pitches is \"\" \
         unless target is \"bars\"), operations (a list of one or more, done in order, each an operation with its own value: {}; \
         count is at most {MAX_STEPS} either way) and extend (true or false).",
        operations_said()
    )
}

pub fn transform_notes(fields: Fields, said: &str) -> Result<Summarised<NotesTransformAsked>, String> {
    within_the_operations_cap(operations_listed(fields)).map_err(|refused| refused.to_string())?;
    summarised("transform_notes", fields, said, transform_asked(fields).ok_or_else(|| refused_quoting(&transform_notes_needs(), said)))
}

fn transform_of(fields: Fields) -> Option<TransformAsked> {
    let named = fields.needed("operation", text)?;
    let operation = OPERATIONS.iter().find(|operation| operation.name == named)?;
    (operation.asked)(fields)
}

fn operations_listed(fields: Fields) -> usize {
    fields.needed("operations", serde_json::Value::as_array).map_or(0, Vec::len)
}

fn transforms_of(fields: Fields) -> Option<Vec<TransformAsked>> {
    let listed = fields.needed("operations", serde_json::Value::as_array).filter(|listed| !listed.is_empty())?;
    listed.iter().map(|each| transform_of(Fields::of(&each_read_for("transform_notes", "operations", each)))).collect()
}

fn transform_asked(fields: Fields) -> Option<NotesTransformAsked> {
    let transforms = transforms_of(fields)?;
    let extend = fields.yes_or_no_left_out_as_no("extend")?;
    match fields.needed("target", text)? {
        "selection" if !fields.is_given("pitches") => Some(NotesTransformAsked::Selection { transforms, extend }),
        "bars" => Some(NotesTransformAsked::Bars {
            track: fields.named("track")?,
            start_bar: fields.needed("start_bar", bar_number)?,
            end_bar: fields.needed("end_bar", bar_number)?,
            pitches: fields.optional("pitches", text)?.unwrap_or_default().to_string(),
            transforms,
            extend,
        }),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "target", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum WordsPutAsked {
    Selection { words: String },
    Bars { track: String, start_bar: u32, end_bar: u32, words: String },
}

const PUT_WORDS_ON_NOTES_NEEDS: &str = "INVALID_INPUT: put_words_on_notes needs target (\"selection\", or \"bars\" with track, \
start_bar and end_bar; track is \"\" and the bars 0 with \"selection\") and words (the words to sing, one line of the song per line).";

pub fn put_words_on_notes(fields: Fields, said: &str) -> Result<Summarised<WordsPutAsked>, String> {
    summarised("put_words_on_notes", fields, said, words_put_asked(fields).ok_or_else(|| refused_quoting(PUT_WORDS_ON_NOTES_NEEDS, said)))
}

fn words_put_asked(fields: Fields) -> Option<WordsPutAsked> {
    let words = fields.needed("words", text)?.to_string();
    match fields.needed("target", text)? {
        "selection" if !fields.is_given("track") => Some(WordsPutAsked::Selection { words }),
        "bars" => Some(WordsPutAsked::Bars {
            track: fields.named("track")?,
            start_bar: fields.needed("start_bar", bar_number)?,
            end_bar: fields.needed("end_bar", bar_number)?,
            words,
        }),
        _ => None,
    }
}
