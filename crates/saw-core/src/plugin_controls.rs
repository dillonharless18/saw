use std::collections::BTreeMap;
use std::fmt;

use crate::notation::{no_track_named, quoted_name};
use crate::tool_input::PluginControlsAsked;
use crate::strip::MASTER_WORDS;
use crate::claudes_curves::{CurveAskRefusal, knob_curve_in_words};
use crate::notation::join_with_and;
use crate::{Automated, Bus, Command, ControlId, EffectSlot, EffectSlotId, KnobCurve, KnobScale, PluginRef, Project, Strip, StripKey, Track, TrackId};

pub const ON_OR_OFF: &str = "on or off";
const WORDS_THAT_NAME_NOTHING: [&str; 13] =
    ["", "param", "parameter", "performance parameter", "automation", "auto", "macro", "control", "ctrl", "cc", "slot", "unassigned", "p"];
const SHOWN_DECIMALS: f32 = 100.0;
const CONTEXT_HEADING: &str = "Plugins' controls, which plugin_controls lists with where each is now:\n";

#[derive(Debug, Clone, PartialEq)]
pub struct PluginControl {
    pub id: u32,
    pub name: String,
    pub unit: String,
    pub least: f32,
    pub most: f32,
    pub value: f32,
    pub value_names: Vec<String>,
    pub logarithmic: bool,
}

impl PluginControl {
    pub fn scale(&self) -> KnobScale {
        let through_the_octaves = self.logarithmic && self.least > 0.0 && self.most > self.least;
        match self.value_names.len() {
            0 if self.unit == ON_OR_OFF => KnobScale::in_steps(self.least, self.most),
            0 if through_the_octaves => KnobScale::logarithmic(self.least, self.most),
            0 => KnobScale::linear(self.least, self.most),
            names => KnobScale::in_steps(self.least, self.least + (names - 1) as f32),
        }
    }

    pub(crate) fn in_words(&self, position: f32) -> String {
        self.shown(self.scale().units_at(position))
    }

    pub(crate) fn shown(&self, units: f32) -> String {
        shown(self, units)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginPlace {
    Instrument,
    Effect(usize),
}

impl PluginPlace {
    pub fn asked(place: u32) -> PluginPlace {
        match place.checked_sub(1) {
            None => PluginPlace::Instrument,
            Some(effect) => PluginPlace::Effect(effect as usize),
        }
    }

    fn on(self, strip: &PluginsOn) -> String {
        match self {
            PluginPlace::Instrument => format!("the instrument on {}", strip.words),
            PluginPlace::Effect(place) => format!("effect {} on {}", place + 1, strip.words),
        }
    }

    fn plugin_of<'p>(self, strip: &PluginsOn<'p>) -> Option<&'p PluginRef> {
        match self {
            PluginPlace::Instrument => strip.instrument,
            PluginPlace::Effect(place) => strip.effects.get(place),
        }
    }

    fn held_in(self, strip: &PluginsOn) -> Option<HeldIn> {
        match self {
            PluginPlace::Instrument => strip.key.track().map(HeldIn::Instrument),
            PluginPlace::Effect(_) => slot_at(strip, self).map(|slot| HeldIn::EffectSlot(slot.id)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeldIn {
    Instrument(TrackId),
    EffectSlot(EffectSlotId),
}

pub(crate) struct PluginsOn<'p> {
    key: StripKey,
    words: String,
    instrument: Option<&'p PluginRef>,
    effects: &'p [PluginRef],
    slots: &'p [EffectSlot],
}

impl<'p> PluginsOn<'p> {
    pub(crate) fn track(track: &'p Track) -> Self {
        PluginsOn {
            key: StripKey::Track(track.id),
            words: quoted_name(&track.name),
            instrument: track.instrument.as_ref(),
            effects: &track.strip.effects,
            slots: &track.strip.effect_slots,
        }
    }

    pub(crate) fn bus(bus: &'p Bus) -> Self {
        PluginsOn {
            key: StripKey::Bus(bus.id),
            words: format!("the bus {}", quoted_name(&bus.name)),
            instrument: None,
            effects: &bus.strip.effects,
            slots: &bus.strip.effect_slots,
        }
    }

    pub(crate) fn master(strip: &'p Strip) -> Self {
        PluginsOn { key: StripKey::Master, words: MASTER_WORDS.to_string(), instrument: None, effects: &strip.effects, slots: &strip.effect_slots }
    }

    fn keyed(project: &'p Project, key: StripKey) -> Option<Self> {
        match key {
            StripKey::Track(track) => project.tracks().iter().find(|t| t.id == track).map(PluginsOn::track),
            StripKey::Bus(bus) => project.bus_with(bus).map(PluginsOn::bus),
            StripKey::Master => Some(PluginsOn::master(&project.master)),
        }
    }

    fn places(&self) -> impl Iterator<Item = PluginPlace> + '_ {
        self.instrument.iter().map(|_| PluginPlace::Instrument).chain((0..self.effects.len()).map(PluginPlace::Effect))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlsOf {
    pub held_in: HeldIn,
    pub plugin: String,
    pub name: String,
    pub controls: Vec<PluginControl>,
}

impl ControlsOf {
    pub fn knobs_told(&self) -> Vec<(&PluginControl, String)> {
        told(&self.controls).named
    }

    fn offers(&self, control: ControlId) -> bool {
        self.controls.iter().any(|offered| offered.id == control.0)
    }

    fn names_of(&self, curves: &[KnobCurve]) -> Option<Vec<String>> {
        let told = self.knobs_told();
        curves.iter().map(|curve| told.iter().find(|(control, _)| control.id == curve.control.0).map(|(_, name)| name.clone())).collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct KnobAsked {
    pub(crate) of: Automated,
    pub(crate) control: PluginControl,
    pub(crate) name: String,
    pub(crate) effect: String,
}

impl KnobAsked {
    pub(crate) fn curve_name(&self) -> String {
        format!("{} curve of {}", self.name, self.effect)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlsChanged {
    pub window_edits: Vec<Command>,
    pub set: Command,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PluginControls {
    pub read: Vec<ControlsOf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginControlsRefused {
    UnknownTrack { name: String, known: Vec<String> },
    NoInstrument { strip: String },
    NoEffect { strip: String, effects: usize, asked: usize },
    NotRead { place: String },
}

impl fmt::Display for PluginControlsRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PluginControlsRefused::UnknownTrack { name, known } => f.write_str(&no_track_named(name, known)),
            PluginControlsRefused::NoInstrument { strip } => write!(f, "{strip} plays no instrument plugin, so it has no place 0."),
            PluginControlsRefused::NoEffect { strip, effects, asked } => {
                write!(f, "{strip} has {}, so it has no effect {asked}.", counted(*effects, "effect", "effects"))
            }
            PluginControlsRefused::NotRead { place } => write!(
                f,
                "SAW has not read the controls of {place} yet: the plugin may still be starting, or be missing. Try again in a moment; if it is still not read, tell the user."
            ),
        }
    }
}

impl std::error::Error for PluginControlsRefused {}

fn counted(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

pub fn says_what_it_does(name: &str) -> bool {
    let words: String = name.chars().filter(|character| !character.is_ascii_digit() && !matches!(character, '#' | '_' | '-' | '.' | ':')).collect();
    !WORDS_THAT_NAME_NOTHING.contains(&words.trim().to_lowercase().as_str())
}

fn names_told(controls: &[PluginControl]) -> Vec<String> {
    let mut times_named: BTreeMap<&str, usize> = BTreeMap::new();
    for control in controls {
        *times_named.entry(&control.name).or_default() += 1;
    }
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    controls
        .iter()
        .map(|control| {
            let count = seen.entry(&control.name).or_default();
            *count += 1;
            if times_named[control.name.as_str()] > 1 { format!("{} {count}", control.name) } else { control.name.clone() }
        })
        .collect()
}

fn number(value: f32) -> String {
    format!("{}", (value * SHOWN_DECIMALS).round() / SHOWN_DECIMALS)
}

fn value_named(control: &PluginControl, value: f32) -> &str {
    let index = (value - control.least).round();
    (index >= 0.0).then(|| control.value_names.get(index as usize)).flatten().map_or("unknown", String::as_str)
}

fn on_or_off(value: f32) -> &'static str {
    if value > 0.0 { "on" } else { "off" }
}

fn with_unit(value: f32, unit: &str) -> String {
    if unit.is_empty() { number(value) } else { format!("{} {unit}", number(value)) }
}

fn control_line(control: &PluginControl, name: &str) -> String {
    if !control.value_names.is_empty() {
        return format!("{name}: one of {}, now {}\n", control.value_names.join(", "), value_named(control, control.value));
    }
    if control.unit == ON_OR_OFF {
        return format!("{name}: on or off, now {}\n", on_or_off(control.value));
    }
    format!("{name}: {} to {}, now {}\n", number(control.least), with_unit(control.most, &control.unit), number(control.value))
}

struct Told<'a> {
    named: Vec<(&'a PluginControl, String)>,
    unnamed: Vec<&'a PluginControl>,
}

fn told(controls: &[PluginControl]) -> Told<'_> {
    let (named, unnamed): (Vec<_>, Vec<_>) = controls.iter().zip(names_told(controls)).partition(|(control, _)| says_what_it_does(&control.name));
    Told { named, unnamed: unnamed.into_iter().map(|(control, _)| control).collect() }
}

fn asked_words(words: &str) -> Vec<String> {
    words.split([',', ' ']).filter(|word| !word.is_empty()).map(str::to_lowercase).collect()
}

fn named_with(name: &str, words: &[String]) -> bool {
    let name = name.to_lowercase();
    words.iter().any(|word| name.contains(word.as_str()))
}

const ASSIGNED_FIRST: &str = "A plugin may offer a control by name only once the user assigns it to a slot in the plugin's \
window (in IK Multimedia's plugins: right-click the control, then Automate); read the controls again once the user has. \
Some plugins still give an assigned slot no name, and then it cannot be set";

fn slots_saying_nothing(slots: usize) -> String {
    counted(slots, "slot whose name says nothing of what it does", "slots whose names say nothing of what they do")
}

fn assigned_first(slots: usize) -> String {
    if slots == 0 { String::new() } else { format!(" It also has {}. {ASSIGNED_FIRST}.", slots_saying_nothing(slots)) }
}

fn unnamed_said(unnamed: &[&PluginControl]) -> String {
    match unnamed.first() {
        None => String::new(),
        Some(first) => format!(
            "It also has {} (such as {}), left out. {ASSIGNED_FIRST}.\n",
            slots_saying_nothing(unnamed.len()),
            quoted_name(&first.name)
        ),
    }
}

fn listing(read: &ControlsOf, place: &str, words: &str) -> String {
    let told = told(&read.controls);
    let plugin = format!("{}, {place},", quoted_name(&read.name));
    let all = told.named.len();
    let wanted = asked_words(words);
    if wanted.is_empty() {
        let lines: String = told.named.iter().map(|(control, name)| control_line(control, name)).collect();
        let heading = if all == 0 { format!("{plugin} has no controls with names that say what they do.\n") } else { format!("{plugin} has {}:\n", counted(all, "control", "controls")) };
        return heading + &lines + &unnamed_said(&told.unnamed);
    }
    let lines: Vec<String> = told.named.iter().filter(|(_, name)| named_with(name, &wanted)).map(|(control, name)| control_line(control, name)).collect();
    if lines.is_empty() {
        return format!("{plugin} has no control named with {}. Give words \"\" to list all {all}.\n", quoted_name(words));
    }
    format!("{plugin} has {} of its {all} controls named with {}:\n{}", lines.len(), quoted_name(words), lines.concat())
}

fn strip_asked<'a>(project: &'a Project, name: &str) -> Result<PluginsOn<'a>, PluginControlsRefused> {
    if name.trim().is_empty() {
        return Ok(PluginsOn::master(&project.master));
    }
    if let Some(track) = project.tracks().iter().find(|track| track.name == name) {
        return Ok(PluginsOn::track(track));
    }
    project.bus_called(name).map(PluginsOn::bus).ok_or_else(|| PluginControlsRefused::UnknownTrack {
        name: name.to_string(),
        known: project.tracks().iter().map(|track| track.name.clone()).collect(),
    })
}

fn plugin_asked<'p>(strip: &PluginsOn<'p>, place: PluginPlace) -> Result<&'p PluginRef, PluginControlsRefused> {
    place.plugin_of(strip).ok_or_else(|| match place {
        PluginPlace::Instrument => PluginControlsRefused::NoInstrument { strip: strip.words.clone() },
        PluginPlace::Effect(asked) => PluginControlsRefused::NoEffect { strip: strip.words.clone(), effects: strip.effects.len(), asked: asked + 1 },
    })
}

impl PluginControls {
    pub fn of_plugin_held_in(&self, held_in: HeldIn, plugin: &str) -> Option<&ControlsOf> {
        self.read.iter().find(|read| read.held_in == held_in && read.plugin == plugin)
    }

    fn of(&self, strip: &PluginsOn, place: PluginPlace) -> Option<&ControlsOf> {
        self.of_plugin_held_in(place.held_in(strip)?, &place.plugin_of(strip)?.id)
    }

    fn read_at(&self, strip: &PluginsOn, place: PluginPlace) -> Result<&ControlsOf, PluginControlsRefused> {
        plugin_asked(strip, place)?;
        self.of(strip, place).ok_or_else(|| PluginControlsRefused::NotRead { place: place.on(strip) })
    }

    pub fn listed(&self, project: &Project, asked: &PluginControlsAsked) -> Result<String, PluginControlsRefused> {
        let strip = strip_asked(project, &asked.track)?;
        let place = PluginPlace::asked(asked.place);
        let read = self.read_at(&strip, place)?;
        Ok(listing(read, &place.on(&strip), &asked.words))
    }

    pub(crate) fn knob_asked(&self, strip: &PluginsOn, place: usize, named: &str) -> Result<KnobAsked, CurveAskRefusal> {
        let effect_place = place.checked_sub(1).map(PluginPlace::Effect).ok_or(CurveAskRefusal::NotAnEffect)?;
        let read = self.read_at(strip, effect_place).map_err(|refused| CurveAskRefusal::EffectNotRead(refused.to_string()))?;
        let effect = format!("{}, {}", quoted_name(&read.name), effect_place.on(strip));
        let told = told(&read.controls);
        let wanted = named.trim().to_lowercase();
        let Some((control, name)) = told.named.iter().find(|(_, name)| name.to_lowercase() == wanted) else {
            return Err(CurveAskRefusal::NoSuchKnob { effect, said: named.trim().to_string(), knobs: told.named.iter().map(|(_, name)| name.clone()).collect() });
        };
        let not_read = || CurveAskRefusal::EffectNotRead(PluginControlsRefused::NotRead { place: effect_place.on(strip) }.to_string());
        let slot = strip.slots.get(place - 1).ok_or_else(not_read)?;
        Ok(KnobAsked { of: Automated::Control { strip: strip.key, effect: slot.id, control: ControlId(control.id) }, control: (*control).clone(), name: name.clone(), effect })
    }

    pub(crate) fn curves_gone_with(&self, plugin: &str, slot: &EffectSlot) -> String {
        if slot.curves.is_empty() {
            return String::new();
        }
        let read = self.of_plugin_held_in(HeldIn::EffectSlot(slot.id), plugin);
        match read.and_then(|read| read.names_of(&slot.curves)) {
            Some(names) => format!(", with its {} {}", join_with_and(&names), if names.len() == 1 { "curve" } else { "curves" }),
            None => format!(", with its {}", counted(slot.curves.len(), "curve", "curves")),
        }
    }

    pub(crate) fn to_set(&self, strip: &PluginsOn, place: PluginPlace, said: &str) -> Result<ControlsAsked, ControlsNotSet> {
        let read = self.read_at(strip, place).map_err(ControlsNotSet::Place)?;
        let asked = controls_set_asked(&read.controls, said).map_err(|refused| ControlsNotSet::Values { plugin: read.name.clone(), refused })?;
        if asked.is_empty() {
            return Err(ControlsNotSet::AlreadySo);
        }
        let to_set = ControlsToSet { strip: strip.key, place, held_in: read.held_in, plugin: read.plugin.clone(), settings: asked.iter().map(|set| (set.id, set.value)).collect() };
        Ok(ControlsAsked { to_set, card: controls_card(&read.name, &place.on(strip), &asked) })
    }

    pub(crate) fn know_set(&mut self, set: &ControlsToSet) {
        let read = self.read.iter_mut().filter(|read| read.held_in == set.held_in);
        for control in read.flat_map(|read| read.controls.iter_mut()) {
            if let Some((_, value)) = set.settings.iter().rev().find(|(id, _)| *id == control.id) {
                control.value = *value;
            }
        }
    }

    pub fn in_words(&self, project: &Project) -> String {
        let lines: String = project
            .tracks()
            .iter()
            .map(PluginsOn::track)
            .chain(project.buses().iter().map(PluginsOn::bus))
            .chain([PluginsOn::master(&project.master)])
            .map(|strip| self.counted_lines(&strip, &|tick| project.position_at(tick).to_string()))
            .collect();
        if lines.is_empty() { String::new() } else { format!("{CONTEXT_HEADING}{lines}") }
    }

    fn counted_lines(&self, strip: &PluginsOn, position: &dyn Fn(u64) -> String) -> String {
        strip
            .places()
            .filter_map(|place| {
                let read = self.of(strip, place)?;
                let on = place.on(strip);
                Some(counted_line(read, &on) + &knob_curves_said(read, &on, slot_at(strip, place), position))
            })
            .collect()
    }
}

fn slot_at<'p>(strip: &PluginsOn<'p>, place: PluginPlace) -> Option<&'p EffectSlot> {
    match place {
        PluginPlace::Instrument => None,
        PluginPlace::Effect(place) => strip.slots.get(place),
    }
}

fn knob_curves_said(read: &ControlsOf, on: &str, slot: Option<&EffectSlot>, position: &dyn Fn(u64) -> String) -> String {
    let Some(slot) = slot else {
        return String::new();
    };
    let offered: String = told(&read.controls)
        .named
        .iter()
        .filter_map(|(control, name)| knob_curve_in_words(control, &format!("{name} curve"), slot.curve_of(ControlId(control.id)), position))
        .map(|said| format!("{}, {on}: {said}\n", quoted_name(&read.name)))
        .collect();
    offered + &no_longer_offered_said(read, on, slot)
}

fn no_longer_offered_said(read: &ControlsOf, on: &str, slot: &EffectSlot) -> String {
    match slot.curves.iter().filter(|curve| !read.offers(curve.control)).count() {
        0 => String::new(),
        kept => format!(
            "{}, {on}: {} the plugin no longer offers, kept and not played\n",
            quoted_name(&read.name),
            counted(kept, "curve on a knob", "curves on knobs")
        ),
    }
}

fn counted_line(read: &ControlsOf, place: &str) -> String {
    let told = told(&read.controls);
    let unnamed = if told.unnamed.is_empty() { String::new() } else { format!(", and {}", counted(told.unnamed.len(), "unnamed slot", "unnamed slots")) };
    format!("{}, {place}: {}{unnamed}\n", quoted_name(&read.name), counted(told.named.len(), "control", "controls"))
}

const NOTHING_GIVEN_TO_SET: &str =
    "no controls were given: give each control's name as plugin_controls lists it, then its value, such as \"Cutoff 1200, Shape Saw\".";
const BETWEEN_NAME_AND_VALUE: [char; 3] = [' ', ':', '='];

#[derive(Debug, Clone, PartialEq)]
pub struct ControlSet {
    pub id: u32,
    pub value: f32,
    pub change: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlsToSet {
    pub strip: StripKey,
    pub place: PluginPlace,
    pub held_in: HeldIn,
    pub plugin: String,
    pub settings: Vec<(u32, f32)>,
}

impl ControlsToSet {
    pub(crate) fn still_held_in(&self, project: &Project) -> bool {
        PluginsOn::keyed(project, self.strip).is_some_and(|strip| {
            self.place.held_in(&strip) == Some(self.held_in) && self.place.plugin_of(&strip).is_some_and(|plugin| plugin.id == self.plugin)
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlsAsked {
    pub to_set: ControlsToSet,
    pub(crate) card: String,
}

pub fn controls_card(plugin: &str, place: &str, set: &[ControlSet]) -> String {
    let changes: Vec<&str> = set.iter().map(|one| one.change.as_str()).collect();
    format!("Controls of {}, {place}: {}", quoted_name(plugin), changes.join(", "))
}

#[derive(Debug, Clone, PartialEq)]
pub enum ControlsSetRefused {
    NothingGiven,
    NotListed { said: String, listed: Vec<String>, slots: usize },
    NotANumber { control: String, range: String, said: String },
    OutOfRange { control: String, range: String, asked: f32 },
    NotANamedValue { control: String, names: Vec<String>, said: String },
    NotOnOrOff { control: String, said: String },
}

impl fmt::Display for ControlsSetRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ControlsSetRefused::NothingGiven => f.write_str(NOTHING_GIVEN_TO_SET),
            ControlsSetRefused::NotListed { said, listed, slots } if listed.is_empty() => {
                write!(f, "{} names no control plugin_controls lists: it lists none, as no control's name says what it does.", quoted_name(said))?;
                f.write_str(&assigned_first(*slots))
            }
            ControlsSetRefused::NotListed { said, listed, slots } => {
                write!(f, "{} names no control plugin_controls lists. Its controls are: {}.", quoted_name(said), listed.join(", "))?;
                f.write_str(&assigned_first(*slots))
            }
            ControlsSetRefused::NotANumber { control, range, said } => write!(f, "{control} takes a number {range}, not {}.", quoted_name(said)),
            ControlsSetRefused::OutOfRange { control, range, asked } => write!(f, "{control} goes {range}, so it cannot be {}.", number(*asked)),
            ControlsSetRefused::NotANamedValue { control, names, said } => write!(f, "{control} is one of {}, not {}.", names.join(", "), quoted_name(said)),
            ControlsSetRefused::NotOnOrOff { control, said } => write!(f, "{control} is {ON_OR_OFF}, not {}.", quoted_name(said)),
        }
    }
}

impl std::error::Error for ControlsSetRefused {}

#[derive(Debug, Clone, PartialEq)]
pub enum ControlsNotSet {
    Place(PluginControlsRefused),
    Values { plugin: String, refused: ControlsSetRefused },
    AlreadySo,
}

impl fmt::Display for ControlsNotSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ControlsNotSet::Place(refused) => refused.fmt(f),
            ControlsNotSet::Values { plugin, refused } => write!(f, "on {}, {refused}", quoted_name(plugin)),
            ControlsNotSet::AlreadySo => f.write_str("those controls are already as asked"),
        }
    }
}

fn value_after<'p>(piece: &'p str, name: &str) -> Option<&'p str> {
    let name_ends = piece.char_indices().map(|(at, _)| at).chain([piece.len()]).nth(name.chars().count())?;
    let (head, rest) = piece.split_at(name_ends);
    let follows_the_name = rest.is_empty() || rest.starts_with(BETWEEN_NAME_AND_VALUE);
    (follows_the_name && head.to_lowercase() == name.to_lowercase()).then(|| rest.trim_start_matches(BETWEEN_NAME_AND_VALUE).trim())
}

fn control_named<'c, 'p>(named: &'c [(&'c PluginControl, String)], piece: &'p str) -> Option<(&'c PluginControl, &'c str, &'p str)> {
    named
        .iter()
        .filter_map(|(control, name)| Some((*control, name.as_str(), value_after(piece, name)?)))
        .max_by_key(|(_, name, _)| name.len())
}

fn range_of(control: &PluginControl) -> String {
    format!("from {} to {}", number(control.least), with_unit(control.most, &control.unit))
}

const HERTZ: &str = "hz";
const THOUSANDS_OF_HERTZ: [&str; 2] = ["khz", "k"];
const HERTZ_IN_A_KILOHERTZ: f32 = 1000.0;

fn in_thousands_of_hertz<'s>(said: &'s str, unit: &str) -> Option<&'s str> {
    if unit != HERTZ {
        return None;
    }
    THOUSANDS_OF_HERTZ.iter().find_map(|ending| said.strip_suffix(ending)).map(str::trim_end)
}

fn number_in(said: &str, unit: &str) -> Option<f32> {
    let lower = said.to_lowercase();
    let unit = unit.to_lowercase();
    let (number, times) = match in_thousands_of_hertz(&lower, &unit) {
        Some(thousands) => (thousands, HERTZ_IN_A_KILOHERTZ),
        None if unit.is_empty() => (lower.as_str(), 1.0),
        None => (lower.strip_suffix(unit.as_str()).map_or(lower.as_str(), str::trim_end), 1.0),
    };
    number.parse::<f32>().ok().filter(|number| number.is_finite()).map(|number| number * times)
}

pub(crate) fn value_asked(control: &PluginControl, name: &str, said: &str) -> Result<f32, ControlsSetRefused> {
    if !control.value_names.is_empty() {
        let index = control.value_names.iter().position(|value| value.to_lowercase() == said.to_lowercase());
        return index.map(|index| control.least + index as f32).ok_or_else(|| ControlsSetRefused::NotANamedValue {
            control: name.to_string(),
            names: control.value_names.clone(),
            said: said.to_string(),
        });
    }
    if control.unit == ON_OR_OFF {
        return match said.to_lowercase().as_str() {
            "on" => Ok(control.most),
            "off" => Ok(control.least),
            _ => Err(ControlsSetRefused::NotOnOrOff { control: name.to_string(), said: said.to_string() }),
        };
    }
    let asked = number_in(said, &control.unit).ok_or_else(|| ControlsSetRefused::NotANumber { control: name.to_string(), range: range_of(control), said: said.to_string() })?;
    if asked < control.least || asked > control.most {
        return Err(ControlsSetRefused::OutOfRange { control: name.to_string(), range: range_of(control), asked });
    }
    Ok(asked)
}

fn shown(control: &PluginControl, value: f32) -> String {
    if !control.value_names.is_empty() {
        return value_named(control, value).to_string();
    }
    if control.unit == ON_OR_OFF {
        return on_or_off(value).to_string();
    }
    with_unit(value, &control.unit)
}

fn one_set_asked(told: &Told, piece: &str) -> Result<Option<ControlSet>, ControlsSetRefused> {
    let listed = || told.named.iter().map(|(_, name)| name.clone()).collect();
    let (control, name, said) = control_named(&told.named, piece).ok_or_else(|| ControlsSetRefused::NotListed { said: piece.to_string(), listed: listed(), slots: told.unnamed.len() })?;
    let value = value_asked(control, name, said)?;
    let (now, was) = (shown(control, value), shown(control, control.value));
    Ok((now != was).then(|| ControlSet { id: control.id, value, change: format!("{name} {now} (was {was})") }))
}

pub fn controls_set_asked(controls: &[PluginControl], said: &str) -> Result<Vec<ControlSet>, ControlsSetRefused> {
    let told = told(controls);
    let pieces: Vec<&str> = said.split([',', ';', '\n']).map(str::trim).filter(|piece| !piece.is_empty()).collect();
    if pieces.is_empty() {
        return Err(ControlsSetRefused::NothingGiven);
    }
    let asked: Vec<Option<ControlSet>> = pieces.into_iter().map(|piece| one_set_asked(&told, piece)).collect::<Result<_, _>>()?;
    let asked: Vec<ControlSet> = asked.into_iter().flatten().collect();
    Ok(asked.iter().enumerate().filter(|(at, set)| !asked[at + 1..].iter().any(|later| later.id == set.id)).map(|(_, set)| set.clone()).collect())
}
