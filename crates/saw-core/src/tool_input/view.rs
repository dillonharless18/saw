use std::ops::RangeInclusive;

use serde::Serialize;

use super::fields::{Fields, bar_number, refused_quoting, step_names, step_ticks, text, whole_from_one, whole_in, yes_or_no};
use super::notes::BarsAsked;
use super::settings::UNCHANGED;
use super::the_old_reverb::refused_if_naming_the_old_reverb;
use crate::{CHAT_WIDTHS, CLICK_LENGTHS_MS, CLICK_SEMITONES, CLICK_VOLUMES, SONG_MAP_HEIGHTS, TRACK_LIST_WIDTHS, ToolbarItem};

const RECORD_INPUTS: [&str; 2] = ["keys", "voice"];
const THEMES: [&str; 3] = ["system", "light", "dark"];
const NO_SELECTION: &str = "none";
const REPLACE: &str = "replace";
const SELECT_HOWS: [&str; 3] = [REPLACE, "add", "remove"];
const APPLY: &str = "apply";
const LAYOUT_ACTIONS: [&str; 3] = ["save", "update", "delete"];
pub const STRIP_ICONS: [&str; 5] = ["chat", "lyrics", "lens", "teachSounds", "settings"];

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged, rename_all_fields = "camelCase")]
pub enum SelectAsked {
    Nothing(&'static str),
    ClipAtBar { clip_at_bar: u32 },
    NamedNotes { named_notes: String, how: &'static str },
    PitchesInBars { start_bar: u32, end_bar: u32, start_beat: Option<u32>, end_beat: Option<u32>, pitches: String, how: &'static str },
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewAsked {
    pub track: Option<String>,
    pub grid_ticks: Option<u64>,
    pub bars: Option<BarsAsked>,
    pub select: Option<SelectAsked>,
    pub record_input: Option<&'static str>,
    pub key_snap: Option<bool>,
    pub metronome: Option<bool>,
    pub count_in: Option<bool>,
    pub record_snap: Option<bool>,
    pub clips_shown: Option<bool>,
    pub sound_menus: Option<bool>,
    pub click_volume: Option<u8>,
    pub click_pitch: Option<i8>,
    pub click_length: Option<u8>,
    pub pan_knobs: Option<bool>,
    pub behind_switches: Option<bool>,
    pub theme: Option<&'static str>,
    pub colours: Option<String>,
    pub toolbar_hidden: Option<Vec<ToolbarItem>>,
    pub strip: Option<Vec<&'static str>>,
    pub track_list_width: Option<u16>,
    pub chat_width: Option<u16>,
    pub song_map_height: Option<u16>,
    pub layout: Option<String>,
    pub layout_action: Option<&'static str>,
}

fn bars_of(fields: Fields, start: &str, end: &str) -> Option<Option<BarsAsked>> {
    if !fields.is_given(start) && !fields.is_given(end) {
        return Some(None);
    }
    let (start_bar, end_bar) = (fields.needed(start, bar_number)?, fields.needed(end, bar_number)?);
    (start_bar <= end_bar).then_some(Some(BarsAsked { start_bar, end_bar }))
}

fn grid_of(fields: Fields) -> Option<Option<u64>> {
    fields.optional("grid", step_ticks)
}

const ONLY_WITH_BARS: [&str; 3] = ["select_pitches", "select_start_beat", "select_end_beat"];

fn any_given_only_with_bars(fields: Fields) -> bool {
    ONLY_WITH_BARS.iter().any(|name| fields.is_given(name))
}

fn how_of(fields: Fields) -> Option<&'static str> {
    let how = fields.optional("select_how", |value| {
        let how = text(value)?;
        SELECT_HOWS.into_iter().find(|each| *each == how)
    })?;
    Some(how.unwrap_or(REPLACE))
}

fn named_notes_asked(fields: Fields) -> Option<SelectAsked> {
    let lines = fields.needed("select_notes", text)?;
    let how = how_of(fields)?;
    let no_bars = bars_of(fields, "select_start_bar", "select_end_bar") == Some(None);
    (!any_given_only_with_bars(fields) && no_bars).then(|| SelectAsked::NamedNotes { named_notes: lines.to_string(), how })
}

fn pitches_in_bars_asked(fields: Fields) -> Option<SelectAsked> {
    let BarsAsked { start_bar, end_bar } = bars_of(fields, "select_start_bar", "select_end_bar")??;
    let start_beat = fields.optional("select_start_beat", whole_from_one)?;
    let end_beat = fields.optional("select_end_beat", whole_from_one)?;
    let pitches = fields.optional("select_pitches", text)?.unwrap_or_default();
    let how = how_of(fields)?;
    Some(SelectAsked::PitchesInBars { start_bar, end_bar, start_beat, end_beat, pitches: pitches.to_string(), how })
}

fn clip_asked(fields: Fields) -> Option<SelectAsked> {
    let clip_at_bar = fields.needed("select_start_bar", bar_number)?;
    (!fields.is_given("select_end_bar")).then_some(SelectAsked::ClipAtBar { clip_at_bar })
}

fn selection_asked(fields: Fields) -> Option<Option<SelectAsked>> {
    let select = fields.given("select").map(text);
    if select == Some(Some("notes")) {
        return named_notes_asked(fields).map(Some);
    }
    if fields.is_given("select_notes") {
        return None;
    }
    if select == Some(Some("bars")) {
        return pitches_in_bars_asked(fields).map(Some);
    }
    if any_given_only_with_bars(fields) || fields.is_given("select_how") {
        return None;
    }
    if select == Some(Some("clip")) {
        return clip_asked(fields).map(Some);
    }
    if fields.is_given("select_start_bar") || fields.is_given("select_end_bar") {
        return None;
    }
    match select {
        None => Some(None),
        Some(Some(NO_SELECTION)) => Some(Some(SelectAsked::Nothing(NO_SELECTION))),
        Some(_) => None,
    }
}

fn record_input_of(fields: Fields) -> Option<Option<&'static str>> {
    fields.optional("record_input", |value| {
        let input = text(value)?;
        RECORD_INPUTS.into_iter().find(|each| *each == input)
    })
}

fn theme_of(fields: Fields) -> Option<Option<&'static str>> {
    fields.optional("theme", |value| {
        let theme = text(value)?;
        THEMES.into_iter().find(|each| *each == theme)
    })
}

fn toolbar_hidden_of(value: &serde_json::Value) -> Option<Vec<ToolbarItem>> {
    value.as_array()?.iter().map(|name| text(name).and_then(ToolbarItem::named)).collect()
}

fn strip_of(value: &serde_json::Value) -> Option<Vec<&'static str>> {
    let icons: Vec<&'static str> = value.as_array()?.iter().map(|name| text(name).and_then(|name| STRIP_ICONS.into_iter().find(|icon| *icon == name))).collect::<Option<_>>()?;
    let each_once = icons.iter().enumerate().all(|(at, icon)| !icons[..at].contains(icon));
    each_once.then_some(icons)
}

fn strip_icon_names() -> String {
    STRIP_ICONS.map(|icon| format!("\"{icon}\"")).join(", ")
}

fn toolbar_item_names() -> String {
    ToolbarItem::ALL.map(|item| format!("\"{}\"", item.name())).join(", ")
}

fn layout_action_of(fields: Fields) -> Option<Option<&'static str>> {
    let action = fields.optional("layout_action", |value| {
        let action = text(value)?;
        LAYOUT_ACTIONS.into_iter().find(|each| *each == action)
    })?;
    (action.is_none() || fields.is_given("layout")).then_some(action)
}

fn click_volume_of(value: &serde_json::Value) -> Option<u8> {
    whole_in(value, i64::from(*CLICK_VOLUMES.start()), i64::from(*CLICK_VOLUMES.end())).map(|volume| volume as u8)
}

fn click_length_of(value: &serde_json::Value) -> Option<u8> {
    whole_in(value, i64::from(*CLICK_LENGTHS_MS.start()), i64::from(*CLICK_LENGTHS_MS.end())).map(|ms| ms as u8)
}

fn click_pitch_of(value: &serde_json::Value) -> Option<i8> {
    let semitones = match text(value) {
        Some(written) => written.trim().parse::<i64>().ok()?,
        None => whole_in(value, i64::MIN, i64::MAX)?,
    };
    i8::try_from(semitones).ok().filter(|semitones| CLICK_SEMITONES.contains(semitones))
}

fn pixels_within(limits: RangeInclusive<u16>) -> impl Fn(&serde_json::Value) -> Option<u16> {
    move |value| whole_in(value, i64::from(*limits.start()), i64::from(*limits.end())).map(|width| width as u16)
}

fn view_asked(fields: Fields) -> Option<ViewAsked> {
    let asked = ViewAsked {
        track: fields.named_if_given("track")?,
        grid_ticks: grid_of(fields)?,
        bars: bars_of(fields, "show_start_bar", "show_end_bar")?,
        select: selection_asked(fields)?,
        record_input: record_input_of(fields)?,
        key_snap: fields.optional("key_snap", yes_or_no)?,
        metronome: fields.optional("metronome", yes_or_no)?,
        count_in: fields.optional("count_in", yes_or_no)?,
        record_snap: fields.optional("record_snap", yes_or_no)?,
        clips_shown: fields.optional("clips_strip", yes_or_no)?,
        sound_menus: fields.optional("sound_menus", yes_or_no)?,
        click_volume: fields.optional("click_volume", click_volume_of)?,
        click_pitch: fields.optional("click_pitch", click_pitch_of)?,
        click_length: fields.optional("click_length", click_length_of)?,
        pan_knobs: fields.optional("pan_knobs", yes_or_no)?,
        behind_switches: fields.optional("notes_behind_switches", yes_or_no)?,
        theme: theme_of(fields)?,
        colours: fields.named_if_given("colours")?,
        toolbar_hidden: fields.optional("toolbar_hidden", toolbar_hidden_of)?,
        strip: fields.optional("strip", strip_of)?,
        track_list_width: fields.optional("track_list_width", pixels_within(TRACK_LIST_WIDTHS))?,
        chat_width: fields.optional("chat_width", pixels_within(CHAT_WIDTHS))?,
        song_map_height: fields.optional("song_map_height", pixels_within(SONG_MAP_HEIGHTS))?,
        layout: fields.named_if_given("layout")?,
        layout_action: layout_action_of(fields)?,
    };
    asked.asks_for_any().then_some(asked)
}

impl ViewAsked {
    fn asks_for_any(&self) -> bool {
        *self != Self::default()
    }
}

fn set_view_needs() -> String {
    let grids = step_names();
    let toolbar_items = toolbar_item_names();
    let strip_icons = strip_icon_names();
    let (track_list_least, track_list_most) = (TRACK_LIST_WIDTHS.start(), TRACK_LIST_WIDTHS.end());
    let (chat_least, chat_most) = (CHAT_WIDTHS.start(), CHAT_WIDTHS.end());
    let (song_map_least, song_map_most) = (SONG_MAP_HEIGHTS.start(), SONG_MAP_HEIGHTS.end());
    format!(
        "INVALID_INPUT: set_view takes at least one of track (a track's name, or empty to leave it), grid \
         ({grids}, or \"{UNCHANGED}\"), show_start_bar with show_end_bar (whole numbers from 1 \
         in order, or both 0), select (\"{UNCHANGED}\", \"none\", \"bars\" with select_start_bar and \
         select_end_bar, and select_pitches naming the pitches or pads to keep to, separated by commas, or \"\" for every pitch; \"clip\" with select_start_bar alone; or \"notes\" with select_notes naming them, one per line; select_how is \"{REPLACE}\" to make those notes the selection, or with \"bars\" or \"notes\" \"add\" to add them to it or \"remove\" to take them out of it, and \"{REPLACE}\" otherwise; select_pitches is \"\" unless select is \"bars\"; with \"bars\", select_start_beat and select_end_beat \
         are the first beat of the first bar and the last beat of the last bar, whole numbers from 1, or 0 for the whole bar, and are 0 otherwise), record_input (\"keys\", \"voice\", or \"{UNCHANGED}\"), \
         key_snap (\"on\", \"off\", or \"{UNCHANGED}\"), metronome (\"on\", \"off\", or \"{UNCHANGED}\"), count_in (\"on\", \"off\", or \"{UNCHANGED}\"), record_snap (\"on\", \"off\", or \"{UNCHANGED}\"), clips_strip (\"on\", \"off\", or \"{UNCHANGED}\"), sound_menus (\"on\", \"off\", or \"{UNCHANGED}\"), \
         click_volume (a whole number from 0 to 100, or -1), click_pitch (a whole number of semitones from -12 to 12, or \"{UNCHANGED}\"), click_length (a whole number of milliseconds from 10 to 100, or 0), \
         pan_knobs (\"on\", \"off\", or \"{UNCHANGED}\"), notes_behind_switches (\"on\", \"off\", or \"{UNCHANGED}\"), \
         theme (\"system\", \"light\", \"dark\", or \"{UNCHANGED}\"), colours (a colour theme's name, or a saw-theme: line and a name for it, or empty to leave it), \
         toolbar_hidden (every toolbar control to hide, from {toolbar_items}; [] to show them all, or [\"{UNCHANGED}\"]), \
         strip (the icons on the strip, in order, each once, from {strip_icons}; [] for none, or [\"{UNCHANGED}\"]), \
         track_list_width (the track list's width, a whole number of pixels from {track_list_least} to {track_list_most}, or 0), chat_width (the chat's width, a whole number of pixels from {chat_least} to {chat_most}, or 0), \
         song_map_height (the song map's most height, a whole number of pixels from {song_map_least} to {song_map_most}, or 0), \
         layout (\"Write\" or \"Mix\", SAW's own, or a saved layout's name, or empty to leave it) \
         and layout_action (\"{APPLY}\" to apply that layout, or with a name \"save\" to save the layout in the window under it, \"update\" to make that saved layout the one in the window, or \"delete\" to delete it)."
    )
}

pub fn set_view(fields: Fields, said: &str) -> Result<ViewAsked, String> {
    refused_if_naming_the_old_reverb(fields)?;
    view_asked(fields).ok_or_else(|| refused_quoting(&set_view_needs(), said))
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
#[expect(clippy::large_enum_variant, reason = "made once per ask and dropped once answered, so boxing the large variant would only add an allocation")]
pub enum ViewChangeAsked {
    View(ViewAsked),
    NotesBehind(NotesBehindAsked),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotesBehindAsked {
    pub behind_all: Option<bool>,
    pub behind_track: Option<String>,
    pub on_others: Option<bool>,
    pub others_here: Option<bool>,
}

fn notes_behind_asked(fields: Fields) -> Option<NotesBehindAsked> {
    let behind_all = fields.optional("all", yes_or_no)?;
    let on_others = fields.optional("on_others", yes_or_no)?;
    let others_here = fields.optional("others_here", yes_or_no)?;
    let for_a_track = on_others.is_some() || others_here.is_some();
    let behind_track = match (for_a_track, fields.is_given("track")) {
        (true, _) => Some(fields.named("track")?),
        (false, false) => None,
        (false, true) => return None,
    };
    (behind_all.is_some() || for_a_track).then_some(NotesBehindAsked { behind_all, behind_track, on_others, others_here })
}

fn set_notes_behind_needs() -> String {
    format!(
        "INVALID_INPUT: set_notes_behind needs at least one of all (\"on\" or \"off\"), or track (its name) with \
         on_others and others_here (\"on\", \"off\", or \"{UNCHANGED}\" to leave one)."
    )
}

pub fn set_notes_behind(fields: Fields, said: &str) -> Result<NotesBehindAsked, String> {
    notes_behind_asked(fields).ok_or_else(|| refused_quoting(&set_notes_behind_needs(), said))
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "operation", rename_all = "snake_case")]
pub enum SetAsideAsked {
    List,
    BringBack { proposal: u32 },
}

fn set_aside_asked(fields: Fields) -> Option<SetAsideAsked> {
    match fields.needed("operation", text)? {
        "list" => (!fields.is_given("proposal")).then_some(SetAsideAsked::List),
        "bring_back" => {
            Some(SetAsideAsked::BringBack { proposal: fields.needed("proposal", whole_from_one)? })
        }
        _ => None,
    }
}

const SET_ASIDE_PROPOSALS_NEEDS: &str = "INVALID_INPUT: set_aside_proposals needs operation \"list\" with proposal 0, or \"bring_back\" with proposal \
(the number \"list\" gives, a whole number from 1).";

pub fn set_aside_proposals(fields: Fields, said: &str) -> Result<SetAsideAsked, String> {
    set_aside_asked(fields).ok_or_else(|| refused_quoting(SET_ASIDE_PROPOSALS_NEEDS, said))
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VariationPickAsked {
    pub track: String,
    pub variation: String,
}

fn variation_pick_asked(fields: Fields) -> Option<VariationPickAsked> {
    Some(VariationPickAsked {
        track: fields.named_if_given("track")?.unwrap_or_default(),
        variation: fields.named("variation")?,
    })
}

const PICK_VARIATION_NEEDS: &str = "INVALID_INPUT: pick_variation needs variation (the label of one of the open proposal's variations) and track \
(the name of a track the proposal changes, or \"\" to pick it for every track).";

pub fn pick_variation(fields: Fields, said: &str) -> Result<VariationPickAsked, String> {
    variation_pick_asked(fields).ok_or_else(|| refused_quoting(PICK_VARIATION_NEEDS, said))
}
