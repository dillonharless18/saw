use serde::{Deserialize, Serialize};

use super::the_old_reverb::refused_if_naming_the_old_reverb;
use super::fields::{Fields, bar_number, name, number, refused_quoting, text, trimmed, whole, whole_from_one, whole_in, yes_or_no};
use crate::notation::NOTE_NAMES;
use crate::time_signature_change::OFFERED_TIME_SIGNATURES;
use crate::sends::LOUDEST_SEND;
use crate::{AUDIO_WORD, FadeEnd, PointAsked, ValueAsked, ClipChange, CurveSetting, CycleAsked, Cycling, HARD_SIDE, Key, KeyChange, MAX_GLIDE_MS, MixChange, PluginsFound, ProjectSettings, SCALES, SOUNDS, TimeSignature, TrackChange, TrackKind};

const NO_KEY: &str = "none";
pub(super) const UNCHANGED: &str = "unchanged";
const FULL_VOLUME: u8 = 100;
const LEAVE_VOLUME: i64 = -1;
const MOST_A_VOLUME_HOLDS: i64 = 255;
const AN_AUDIO_TRACK: &str = "an audio track, which holds no notes";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyAsked {
    pub root: u8,
    pub scale: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeSignatureAsked {
    pub numerator: u8,
    pub denominator: u8,
}

fn time_signature_asked(value: &serde_json::Value) -> Option<TimeSignatureAsked> {
    let written: String = text(value)?.split_whitespace().collect();
    let offered = OFFERED_TIME_SIGNATURES.iter().find(|offered| **offered == written)?;
    let (numerator, denominator) = offered.split_once('/')?;
    Some(TimeSignatureAsked { numerator: numerator.parse().ok()?, denominator: denominator.parse().ok()? })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsAsked {
    pub time_signature: Option<TimeSignatureAsked>,
    pub length_bars: Option<u32>,
    pub cycle_start_bar: Option<u32>,
    pub cycle_end_bar: Option<u32>,
    pub cycle_start_beat: Option<u32>,
    pub cycle_end_beat: Option<u32>,
    pub cycle_on: Option<bool>,
    pub tempo_bpm: Option<f64>,
    pub key: Option<KeyAsked>,
    pub clear_key: bool,
    pub master_volume: Option<u8>,
}

struct CycleFields {
    start_bar: Option<u32>,
    end_bar: Option<u32>,
    start_beat: Option<u32>,
    end_beat: Option<u32>,
}

const CYCLE_LEFT: CycleFields = CycleFields { start_bar: None, end_bar: None, start_beat: None, end_beat: None };

fn cycle_asked(fields: Fields) -> Option<CycleFields> {
    let named = ["cycle_start_bar", "cycle_end_bar", "cycle_start_beat", "cycle_end_beat"];
    if !named.iter().any(|field| fields.is_given(field)) {
        return Some(CYCLE_LEFT);
    }
    Some(CycleFields {
        start_bar: Some(fields.needed("cycle_start_bar", bar_number)?),
        end_bar: Some(fields.needed("cycle_end_bar", bar_number)?),
        start_beat: fields.optional("cycle_start_beat", whole_from_one)?,
        end_beat: fields.optional("cycle_end_beat", whole_from_one)?,
    })
}

fn key_asked(fields: Fields) -> Option<(Option<KeyAsked>, bool)> {
    let root = fields.given("key_root");
    match fields.given("key_scale") {
        None => match root.map(text) {
            None => Some((None, false)),
            Some(Some(NO_KEY)) => Some((None, true)),
            Some(_) => None,
        },
        Some(scale) => {
            let named = text(root?)?;
            let root = NOTE_NAMES.iter().position(|note| *note == named)? as u8;
            Some((Some(KeyAsked { root, scale: text(scale)?.to_string() }), false))
        }
    }
}

fn settings_asked(fields: Fields) -> Option<SettingsAsked> {
    let cycle = cycle_asked(fields)?;
    let (key, clear_key) = key_asked(fields)?;
    Some(SettingsAsked {
        time_signature: fields.optional("time_signature", time_signature_asked)?,
        length_bars: fields.optional("length_bars", bar_number)?,
        cycle_start_bar: cycle.start_bar,
        cycle_end_bar: cycle.end_bar,
        cycle_start_beat: cycle.start_beat,
        cycle_end_beat: cycle.end_beat,
        cycle_on: fields.optional("cycle", yes_or_no)?,
        tempo_bpm: fields.optional("tempo_bpm", number)?,
        key,
        clear_key,
        master_volume: fields.optional("master_volume", a_percent)?,
    })
}

const CYCLE_BEATS_WITHOUT_ITS_BARS: &str =
    "nothing was changed: cycle_start_beat and cycle_end_beat go with the cycle bars; give cycle_start_bar and cycle_end_bar with them";

const CYCLE_NEEDS_BOTH_BARS_OR_NEITHER: &str = "nothing was changed: give both cycle_start_bar and cycle_end_bar, or neither";

impl TimeSignatureAsked {
    fn usable(self) -> Result<TimeSignature, String> {
        TimeSignature::try_new(self.numerator, self.denominator).map_err(|bad| format!("nothing was changed: {bad}"))
    }
}

impl SettingsAsked {
    pub fn as_settings(&self) -> Result<ProjectSettings, String> {
        Ok(ProjectSettings {
            time_signature: self.time_signature.map(TimeSignatureAsked::usable).transpose()?,
            length_bars: self.length_bars,
            cycle: self.cycle_in_bars()?,
            cycling: self.cycle_on.map(Cycling::on_if),
            tempo_bpm: self.tempo_bpm,
            key: self.key_change()?,
            master_volume: self.master_volume,
        })
    }

    fn cycle_in_bars(&self) -> Result<Option<CycleAsked>, String> {
        let (start_beat, end_beat) = (self.cycle_start_beat, self.cycle_end_beat);
        let beats_given = start_beat.is_some() || end_beat.is_some();
        match (self.cycle_start_bar, self.cycle_end_bar) {
            (Some(start_bar), Some(end_bar)) => Ok(Some(CycleAsked { start_bar, start_beat, end_bar, end_beat })),
            (None, None) if beats_given => Err(CYCLE_BEATS_WITHOUT_ITS_BARS.to_string()),
            (None, None) => Ok(None),
            _ => Err(CYCLE_NEEDS_BOTH_BARS_OR_NEITHER.to_string()),
        }
    }

    fn key_change(&self) -> Result<Option<KeyChange>, String> {
        match (&self.key, self.clear_key) {
            (Some(_), true) => Err("nothing was changed: give a key or ask for none, not both".to_string()),
            (Some(KeyAsked { root, scale }), false) => {
                Ok(Some(KeyChange::Set(Key::named(*root, scale).map_err(|e| format!("nothing was changed: {e}"))?)))
            }
            (None, true) => Ok(Some(KeyChange::Clear)),
            (None, false) => Ok(None),
        }
    }

    fn asks_for_any(&self) -> bool {
        self.time_signature.is_some()
            || self.length_bars.is_some()
            || self.cycle_start_bar.is_some()
            || self.cycle_on.is_some()
            || self.tempo_bpm.is_some()
            || self.key.is_some()
            || self.clear_key
            || self.master_volume.is_some()
    }
}

fn set_project_needs() -> String {
    format!(
        "INVALID_INPUT: set_project needs at least one of time_signature (one of {}), length_bars (a whole number from 1), \
         cycle_start_bar with cycle_end_bar (whole numbers from 1, both or neither; with them, cycle_start_beat and \
         cycle_end_beat, whole numbers from 1, for a cycle that starts or ends inside a bar), cycle (\"on\" or \"off\"), \
         tempo_bpm (a number), the key (key_root, one of {}, with key_scale; or key_root \"{NO_KEY}\" with \
         key_scale \"{UNCHANGED}\"), master_volume (a whole number from 0 to {FULL_VOLUME}); \
         0 leaves a setting alone, \"{UNCHANGED}\" leaves the time signature, the cycle or the key alone, and {LEAVE_VOLUME} the master volume.",
        OFFERED_TIME_SIGNATURES.join(" "),
        NOTE_NAMES.join(" ")
    )
}

fn no_such_scale(scale: &str) -> String {
    let scales: Vec<&str> = SCALES.iter().map(|each| each.id).collect();
    format!("INVALID_INPUT: there is no scale \"{scale}\". The scales are {}.", scales.join(", "))
}

pub fn set_project(fields: Fields, said: &str) -> Result<SettingsAsked, String> {
    refused_if_naming_the_old_reverb(fields)?;
    let settings = settings_asked(fields).filter(SettingsAsked::asks_for_any).ok_or_else(|| refused_quoting(&set_project_needs(), said))?;
    match &settings.key {
        Some(key) if !SCALES.iter().any(|each| each.id == key.scale) => Err(no_such_scale(&key.scale)),
        _ => Ok(settings),
    }
}

pub const PLUGIN_OPERATIONS: [&str; 7] = ["set_plugin", "clear_plugin", "add_effect", "remove_effect", "move_effect", "effect_off", "effect_on"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum TrackChangeAsked {
    Add { name: Option<String>, sound: String },
    Duplicate { track: String, name: Option<String> },
    Rename { track: String, name: String },
    Delete { track: String },
    Move { track: String, place: usize },
    SetSound { track: String, sound: String },
    SetGlide { track: String, ms: u64 },
    SetPan { track: String, pan: i8 },
    SetCurve {
        track: String,
        setting: CurveSetting,
        to: String,
        place: usize,
        points: Vec<PointAsked>,
    },
    ChangePoint {
        track: String,
        setting: CurveSetting,
        to: String,
        place: usize,
        points: Vec<PointAsked>,
    },
    SetPlugin { track: String, plugin: String },
    ClearPlugin { track: String },
    AddEffect { track: String, plugin: String },
    RemoveEffect { track: String, place: usize },
    MoveEffect { track: String, place: usize, to: String },
    SwitchEffect { track: String, place: usize, on: bool },
    SetSoundSettings { track: String, settings: String },
    SetPluginControls { track: String, place: u32, controls: String },
    AddBus { name: Option<String> },
    RenameBus { bus: String, name: String },
    DeleteBus { bus: String },
    Route { track: String, to: String },
    SetSend { track: String, to: String, amount: u8 },
    RemoveSend { track: String, to: String },
}

impl TrackChangeAsked {
    pub fn as_change<'a>(&'a self, found: &'a PluginsFound) -> TrackChange<'a> {
        match self {
            TrackChangeAsked::Add { name, sound } => TrackChange::Add { name: name.as_deref(), sound },
            TrackChangeAsked::Duplicate { track, name } => TrackChange::Duplicate { track, name: name.as_deref() },
            TrackChangeAsked::Rename { track, name } => TrackChange::Rename { track, name },
            TrackChangeAsked::Delete { track } => TrackChange::Delete { track },
            TrackChangeAsked::Move { track, place } => TrackChange::Move { track, place: *place },
            TrackChangeAsked::SetSound { track, sound } => TrackChange::SetSound { track, sound },
            TrackChangeAsked::SetGlide { track, ms } => TrackChange::SetGlide { track, ms: *ms },
            TrackChangeAsked::SetPan { track, pan } => TrackChange::SetPan { track, pan: *pan },
            TrackChangeAsked::SetCurve { track, setting, to, place, points } => TrackChange::SetCurve { track, setting: *setting, to, place: *place, points },
            TrackChangeAsked::ChangePoint { track, setting, to, place, points } => {
                TrackChange::ChangePoint { track, setting: *setting, to, place: *place, points }
            }
            TrackChangeAsked::SetPlugin { track, plugin } => TrackChange::SetPlugin { track, plugin, found },
            TrackChangeAsked::ClearPlugin { track } => TrackChange::ClearPlugin { track, found },
            TrackChangeAsked::AddEffect { track, plugin } => TrackChange::AddEffect { track, effect: plugin, found },
            TrackChangeAsked::RemoveEffect { track, place } => TrackChange::RemoveEffect { track, place: *place, found },
            TrackChangeAsked::MoveEffect { track, place, to } => TrackChange::MoveEffect { track, place: *place, to, found },
            TrackChangeAsked::SwitchEffect { track, place, on } => TrackChange::SwitchEffect { track, place: *place, on: *on, found },
            TrackChangeAsked::SetSoundSettings { track, settings } => TrackChange::SetSoundSettings { track, said: settings },
            TrackChangeAsked::SetPluginControls { track, place, controls } => TrackChange::SetPluginControls { track, place: *place, said: controls },
            TrackChangeAsked::AddBus { name } => TrackChange::AddBus { name: name.as_deref() },
            TrackChangeAsked::RenameBus { bus, name } => TrackChange::RenameBus { bus, name },
            TrackChangeAsked::DeleteBus { bus } => TrackChange::DeleteBus { bus },
            TrackChangeAsked::Route { track, to } => TrackChange::Route { track, to },
            TrackChangeAsked::SetSend { track, to, amount } => TrackChange::SetSend { track, to, amount: *amount },
            TrackChangeAsked::RemoveSend { track, to } => TrackChange::RemoveSend { track, to },
        }
    }

    pub fn is_about_plugins(&self) -> bool {
        match self {
            TrackChangeAsked::SetPlugin { .. }
            | TrackChangeAsked::ClearPlugin { .. }
            | TrackChangeAsked::AddEffect { .. }
            | TrackChangeAsked::RemoveEffect { .. }
            | TrackChangeAsked::MoveEffect { .. }
            | TrackChangeAsked::SwitchEffect { .. } => true,
            TrackChangeAsked::Add { .. }
            | TrackChangeAsked::Duplicate { .. }
            | TrackChangeAsked::Rename { .. }
            | TrackChangeAsked::Delete { .. }
            | TrackChangeAsked::Move { .. }
            | TrackChangeAsked::SetSound { .. }
            | TrackChangeAsked::SetGlide { .. }
            | TrackChangeAsked::SetPan { .. }
            | TrackChangeAsked::SetCurve { .. }
            | TrackChangeAsked::ChangePoint { .. }
            | TrackChangeAsked::SetSoundSettings { .. }
            | TrackChangeAsked::SetPluginControls { .. }
            | TrackChangeAsked::AddBus { .. }
            | TrackChangeAsked::RenameBus { .. }
            | TrackChangeAsked::DeleteBus { .. }
            | TrackChangeAsked::Route { .. }
            | TrackChangeAsked::SetSend { .. }
            | TrackChangeAsked::RemoveSend { .. } => false,
        }
    }

    pub fn adds_an_audio_track(&self) -> bool {
        matches!(self, TrackChangeAsked::Add { sound, .. } if TrackKind::called(sound) == Some(TrackKind::Audio))
    }

    fn sound(&self) -> Option<&str> {
        match self {
            TrackChangeAsked::Add { sound, .. } | TrackChangeAsked::SetSound { sound, .. } => Some(sound),
            _ => None,
        }
    }
}

fn amount_in(fields: Fields, lowest: i64, highest: i64) -> Option<i64> {
    fields.needed("amount", |value| whole_in(value, lowest, highest))
}

fn track_change_asked(fields: Fields) -> Option<TrackChangeAsked> {
    let operation = fields.needed("operation", text)?;
    if operation == "add" {
        return Some(TrackChangeAsked::Add { name: fields.named_if_given("name")?, sound: fields.named("sound")? });
    }
    if operation == "add_bus" {
        return Some(TrackChangeAsked::AddBus { name: fields.named_if_given("name")? });
    }
    match operation {
        "set_curve" => return curve_asked(fields, |key, points| TrackChangeAsked::SetCurve { track: key.track, setting: key.setting, to: key.to, place: key.place, points }),
        "change_point" => {
            return curve_asked(fields, |key, points| TrackChangeAsked::ChangePoint { track: key.track, setting: key.setting, to: key.to, place: key.place, points });
        }
        "add_effect" | "remove_effect" | "move_effect" | "effect_off" | "effect_on" => return effect_change_asked(fields, operation),
        "set_plugin_controls" => return plugin_controls_set_asked(fields),
        _ => {}
    }
    let track = fields.named("track")?;
    Some(match operation {
        "duplicate" => TrackChangeAsked::Duplicate { track, name: fields.named_if_given("name")? },
        "rename" => TrackChangeAsked::Rename { track, name: fields.named("name")? },
        "delete" => TrackChangeAsked::Delete { track },
        "move" => TrackChangeAsked::Move { track, place: fields.needed("amount", whole_from_one)? as usize - 1 },
        "set_sound" => TrackChangeAsked::SetSound { track, sound: fields.named("sound")? },
        "rename_bus" => TrackChangeAsked::RenameBus { bus: track, name: fields.named("name")? },
        "delete_bus" => TrackChangeAsked::DeleteBus { bus: track },
        "route" => TrackChangeAsked::Route { track, to: fields.named_if_given("name")?.unwrap_or_default() },
        "set_send" => TrackChangeAsked::SetSend { track, to: fields.named("name")?, amount: amount_in(fields, 0, i64::from(LOUDEST_SEND))? as u8 },
        "remove_send" => TrackChangeAsked::RemoveSend { track, to: fields.named("name")? },
        "set_glide" => TrackChangeAsked::SetGlide { track, ms: amount_in(fields, 0, i64::from(MAX_GLIDE_MS))? as u64 },
        "set_pan" => TrackChangeAsked::SetPan { track, pan: amount_in(fields, -i64::from(HARD_SIDE), i64::from(HARD_SIDE))? as i8 },
        "set_plugin" => TrackChangeAsked::SetPlugin { track, plugin: fields.needed("plugin", name)?.to_string() },
        "clear_plugin" => TrackChangeAsked::ClearPlugin { track },
        "set_sound_settings" => TrackChangeAsked::SetSoundSettings { track, settings: fields.needed("sound_settings", name)?.to_string() },
        _ => return None,
    })
}

fn plugin_controls_set_asked(fields: Fields) -> Option<TrackChangeAsked> {
    Some(TrackChangeAsked::SetPluginControls {
        track: track_or_master(fields, "track")?,
        place: amount_in(fields, 0, i64::from(u32::MAX))? as u32,
        controls: fields.needed("controls", name)?.to_string(),
    })
}

fn effect_change_asked(fields: Fields, operation: &str) -> Option<TrackChangeAsked> {
    let track = track_or_master(fields, "track")?;
    let place = || Some(fields.needed("amount", whole_from_one)? as usize - 1);
    Some(match operation {
        "add_effect" => TrackChangeAsked::AddEffect { track, plugin: fields.needed("plugin", name)?.to_string() },
        "remove_effect" => TrackChangeAsked::RemoveEffect { track, place: place()? },
        "move_effect" => TrackChangeAsked::MoveEffect { track, place: place()?, to: track_or_master(fields, "name")? },
        "effect_off" | "effect_on" => TrackChangeAsked::SwitchEffect { track, place: place()?, on: operation == "effect_on" },
        _ => return None,
    })
}

pub(super) fn track_or_master(fields: Fields, field: &str) -> Option<String> {
    fields.optional(field, text).map(|given| given.map(trimmed).unwrap_or_default())
}

struct CurveKey {
    track: String,
    setting: CurveSetting,
    to: String,
    place: usize,
}

fn curve_asked(fields: Fields, asked: impl FnOnce(CurveKey, Vec<PointAsked>) -> TrackChangeAsked) -> Option<TrackChangeAsked> {
    let setting = fields.needed("setting", curve_setting)?;
    let (to, place) = match setting {
        CurveSetting::Send => (fields.named("name")?, 0),
        CurveSetting::Control => (fields.named("name")?, amount_in(fields, 0, i64::from(u32::MAX))? as usize),
        _ => (String::new(), 0),
    };
    let key = CurveKey { track: track_or_master(fields, "track")?, setting, to, place };
    Some(asked(key, fields.needed("points", points_asked)?))
}

fn curve_setting(value: &serde_json::Value) -> Option<CurveSetting> {
    serde_json::from_value(value.clone()).ok()
}

fn points_asked(value: &serde_json::Value) -> Option<Vec<PointAsked>> {
    value.as_array()?.iter().map(point_asked).collect()
}

fn point_asked(value: &serde_json::Value) -> Option<PointAsked> {
    let point = Fields::of(value);
    Some(PointAsked {
        at: point.needed("at", text)?.to_string(),
        value: point.needed("value", value_asked)?,
        bend: point.optional("bend", whole)?.unwrap_or_default(),
    })
}

fn value_asked(value: &serde_json::Value) -> Option<ValueAsked> {
    whole(value).map(ValueAsked::Whole).or_else(|| Some(ValueAsked::Said(text(value)?.to_string())))
}

fn change_track_needs() -> String {
    format!(
        "INVALID_INPUT: change_track needs operation with what it acts on: add with sound (and name, or empty to have it numbered by its place, \"Track 2\"), \
         duplicate with track (and name, or empty to have it named after the original), \
         rename with track and name, delete with track, \
         move with track and amount (the place to move it to among the tracks, from 1 at the top), set_sound with track and sound, \
         set_glide with track and amount (the glide time: a whole number of milliseconds from 0 to {MAX_GLIDE_MS}), \
         set_pan with track and amount (the pan: a whole number from -{HARD_SIDE}, hard left, to {HARD_SIDE}, hard right, 0 at the centre), \
         set_curve with setting (volume, pan, master_volume, send or control), track (\"\" for master_volume or the master's effects), \
         name (for send, the bus sent to; for control, the knob as plugin_controls lists it), amount (for control, the effect's place among the strip's effects, from 1) and points (a list of \
         {{at, value, bend}}, at a moment such as \"3.2.000\", value a whole number, or for control the knob's value in its units or one of its named values as a string, \
         and bend one from -100 to 100, 0 straight; an empty list clears the curve), \
         change_point with setting, track, name (for send or control), amount (for control) and points (the point as it is, then what it becomes, or alone to delete it), \
         set_plugin with track and plugin (the id of an instrument plugin SAW has found), clear_plugin with track, \
         add_effect with track (\"\" for the master) and plugin (the id of an effect plugin SAW has found), \
         remove_effect with track (\"\" for the master) and amount (the effect's place among its effects, from 1), \
         move_effect with track (\"\" for the master), amount (the effect's place among its effects, from 1) and name (the track to move it onto, last among its effects, or \"\" for the master), \
         effect_off or effect_on with track (\"\" for the master) and amount (the effect's place among its effects, from 1), \
         set_sound_settings with track and sound_settings (settings and values, such as \"breath 0.3, vibrato 0.01\", or \"default\"), \
         set_plugin_controls with track (\"\" for the master), amount (0 for the instrument plugin, n for effect n) and controls (each control's name as plugin_controls lists it with its value, such as \"Cutoff 1200, Shape Saw\"), \
         add_bus with name (or empty to have it numbered, \"Bus 1\"), rename_bus with track (the bus) and name, delete_bus with track (the bus), \
         route with track and name (the bus it goes to, or empty for Master), \
         set_send with track (the track or bus sending), name (the bus it sends to) and amount (0 to {LOUDEST_SEND}), \
         or remove_send with track and name (the bus it sends to)."
    )
}

fn sounds_said() -> String {
    let sounds = SOUNDS.iter().map(|sound| format!("{} ({})", sound.id(), sound.track_name()));
    let every_kind: Vec<String> = sounds.chain([format!("{AUDIO_WORD} ({AN_AUDIO_TRACK})")]).collect();
    every_kind.join(", ")
}

pub fn change_track(fields: Fields, said: &str) -> Result<TrackChangeAsked, String> {
    refused_if_naming_the_old_reverb(fields)?;
    let change = track_change_asked(fields).ok_or_else(|| refused_quoting(&change_track_needs(), said))?;
    match change.sound() {
        Some(sound) if TrackKind::called(sound).is_none() => Err(format!("INVALID_INPUT: there is no sound \"{sound}\". The sounds are {}.", sounds_said())),
        _ => Ok(change),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ClipChangeAsked {
    Split { track: String, bar: u32 },
    Rename { track: String, bar: u32, name: String },
    Delete { track: String, bar: u32 },
    Move { track: String, bar: u32, to_bar: u32, to_track: Option<String> },
    Duplicate { track: String, bar: u32, to_bar: Option<u32>, to_track: Option<String> },
    Resize { track: String, bar: u32, start_bar: Option<u32>, end_bar: Option<u32> },
    Loop { track: String, bar: u32, end_bar: u32 },
    Unloop { track: String, bar: u32 },
    Create { track: String, start_bar: u32, end_bar: u32, name: String },
    Fade { track: String, bar: u32, end: FadeEnd, seconds: f64 },
    Crossfade { track: String, bar: u32, seconds: f64 },
    Import {
        track: Option<String>,
        bar: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pick: Option<u32>,
    },
}

impl ClipChangeAsked {
    pub fn as_change(&self) -> ClipChange<'_> {
        match self {
            ClipChangeAsked::Split { track, bar } => ClipChange::Split { track, bar: *bar },
            ClipChangeAsked::Rename { track, bar, name } => ClipChange::Rename { track, bar: *bar, name },
            ClipChangeAsked::Delete { track, bar } => ClipChange::Delete { track, bar: *bar },
            ClipChangeAsked::Move { track, bar, to_bar, to_track } => {
                ClipChange::Move { track, bar: *bar, to_bar: *to_bar, to_track: to_track.as_deref() }
            }
            ClipChangeAsked::Duplicate { track, bar, to_bar, to_track } => {
                ClipChange::Duplicate { track, bar: *bar, to_bar: *to_bar, to_track: to_track.as_deref() }
            }
            ClipChangeAsked::Resize { track, bar, start_bar, end_bar } => {
                ClipChange::Resize { track, bar: *bar, start_bar: *start_bar, end_bar: *end_bar }
            }
            ClipChangeAsked::Loop { track, bar, end_bar } => ClipChange::Loop { track, bar: *bar, end_bar: *end_bar },
            ClipChangeAsked::Unloop { track, bar } => ClipChange::Unloop { track, bar: *bar },
            ClipChangeAsked::Create { track, start_bar, end_bar, name } => {
                ClipChange::Create { track, start_bar: *start_bar, end_bar: *end_bar, name }
            }
            ClipChangeAsked::Fade { track, bar, end, seconds } => ClipChange::Fade { track, bar: *bar, end: *end, seconds: *seconds },
            ClipChangeAsked::Crossfade { track, bar, seconds } => ClipChange::Crossfade { track, bar: *bar, seconds: *seconds },
            ClipChangeAsked::Import { track, bar, .. } => ClipChange::Import { track: track.as_deref(), bar: *bar, audio: None },
        }
    }
}

fn bars_in_order(start_bar: u32, end_bar: u32) -> Option<(u32, u32)> {
    (end_bar >= start_bar).then_some((start_bar, end_bar))
}

fn clip_change_asked(fields: Fields) -> Option<ClipChangeAsked> {
    let operation = fields.needed("operation", text)?;
    if operation == "import" {
        return Some(ClipChangeAsked::Import { track: fields.named_if_given("track")?, bar: fields.needed("bar", bar_number)?, pick: None });
    }
    let track = fields.named("track")?;
    if operation == "create" {
        return clip_created(fields, track);
    }
    let bar = fields.needed("bar", bar_number)?;
    let another_bar = |field: &str| fields.needed(field, bar_number);
    let another_bar_if_given = |field: &str| fields.optional(field, bar_number);
    Some(match operation {
        "split" => ClipChangeAsked::Split { track, bar },
        "rename" => ClipChangeAsked::Rename { track, bar, name: fields.named("name")? },
        "delete" => ClipChangeAsked::Delete { track, bar },
        "move" => ClipChangeAsked::Move { track, bar, to_bar: another_bar("to_bar")?, to_track: fields.named_if_given("to_track")? },
        "duplicate" => ClipChangeAsked::Duplicate { track, bar, to_bar: another_bar_if_given("to_bar")?, to_track: fields.named_if_given("to_track")? },
        "resize" => ClipChangeAsked::Resize { track, bar, start_bar: another_bar_if_given("start_bar")?, end_bar: another_bar_if_given("end_bar")? },
        "loop" => ClipChangeAsked::Loop { track, bar, end_bar: another_bar("end_bar")? },
        "unloop" => ClipChangeAsked::Unloop { track, bar },
        "fade_in" => ClipChangeAsked::Fade { track, bar, end: FadeEnd::In, seconds: fields.needed("seconds", seconds_long)? },
        "fade_out" => ClipChangeAsked::Fade { track, bar, end: FadeEnd::Out, seconds: fields.needed("seconds", seconds_long)? },
        "crossfade" => ClipChangeAsked::Crossfade { track, bar, seconds: fields.needed("seconds", seconds_long)? },
        _ => return None,
    })
}

fn seconds_long(value: &serde_json::Value) -> Option<f64> {
    number(value).filter(|seconds| seconds.is_finite() && *seconds >= 0.0)
}

fn clip_created(fields: Fields, track: String) -> Option<ClipChangeAsked> {
    let (start_bar, end_bar) = bars_in_order(fields.needed("start_bar", bar_number)?, fields.needed("end_bar", bar_number)?)?;
    Some(ClipChangeAsked::Create { track, start_bar, end_bar, name: fields.named_if_given("name")?.unwrap_or_default() })
}

const CHANGE_CLIP_NEEDS: &str = "INVALID_INPUT: change_clip needs operation with what it acts on: split with track (its name) and bar \
(a whole number from 1, the bar the second part starts at), rename with track, bar (any bar the clip plays) \
and name (not empty), delete with track and bar (any bar the clip plays), move with track, bar (any bar the clip \
plays), to_bar (a whole number from 1, the bar its first bar moves to) and to_track (the track it moves to, or \"\" for its own), duplicate with track, bar (any bar the \
clip plays), to_bar (the copy's first bar, or 0 for straight after the clip, or for the same bars on another track) and to_track (the track it is copied to, or \"\" for its own), resize with track, bar (any bar \
the clip plays), start_bar (its new first bar, or 0 to keep its start) and end_bar (its new last bar, or 0 to keep its end), loop with track, \
bar (any bar the clip or its repeats play) and end_bar (a whole number from 1, the last bar its repeats reach), unloop with track and bar (any \
bar the clip or its repeats play), fade_in or fade_out with track, bar (any bar the audio clip or its repeats play) and seconds \
(how long the fade lasts, 0 to take it off), crossfade with track, bar (any bar the audio clip or its repeats play) and seconds \
(how long it crossfades into the clip starting where it ends, 0 to take it off), create with track, start_bar and \
end_bar (whole numbers from 1, the end not before the start) and name (\"\" for the track's name), or import with track (an audio track, \
or \"\" for a new one) and bar (a whole number from 1, where the audio starts).";

pub fn change_clip(fields: Fields, said: &str) -> Result<ClipChangeAsked, String> {
    clip_change_asked(fields).ok_or_else(|| refused_quoting(CHANGE_CLIP_NEEDS, said))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MixAsked {
    pub track: String,
    pub muted: Option<bool>,
    pub soloed: Option<bool>,
    pub volume_percent: Option<u8>,
}

fn a_percent(value: &serde_json::Value) -> Option<u8> {
    whole_in(value, 0, MOST_A_VOLUME_HOLDS).map(|volume| volume as u8)
}

fn mix_asked(fields: Fields) -> Option<MixAsked> {
    let asked = MixAsked {
        track: fields.named("track")?,
        muted: fields.optional("muted", yes_or_no)?,
        soloed: fields.optional("soloed", yes_or_no)?,
        volume_percent: fields.optional("volume", a_percent)?,
    };
    asked.asks_for_any().then_some(asked)
}

impl MixAsked {
    pub fn as_change(&self) -> MixChange<'_> {
        MixChange { track: &self.track, muted: self.muted, soloed: self.soloed, volume_percent: self.volume_percent }
    }

    fn asks_for_any(&self) -> bool {
        self.muted.is_some() || self.soloed.is_some() || self.volume_percent.is_some()
    }
}

fn mix_track_needs() -> String {
    format!(
        "INVALID_INPUT: mix_track needs track (its name) and at least one of muted (\"on\" or \"off\"), soloed (\"on\" \
         or \"off\") and volume (a whole number from 0 to {FULL_VOLUME}); \"{UNCHANGED}\" leaves a switch as it is, and {LEAVE_VOLUME} the volume."
    )
}

pub fn mix_track(fields: Fields, said: &str) -> Result<MixAsked, String> {
    mix_asked(fields).ok_or_else(|| refused_quoting(&mix_track_needs(), said))
}
