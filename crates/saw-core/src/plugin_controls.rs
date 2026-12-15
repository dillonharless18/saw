use std::collections::BTreeMap;
use std::fmt;

use crate::notation::{quoted, quoted_name};
use crate::tool_input::PluginControlsAsked;
use crate::{Command, PluginRef, Project, Track, TrackId};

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

    fn on(self, track: &Track) -> String {
        match self {
            PluginPlace::Instrument => format!("the instrument on {}", quoted_name(&track.name)),
            PluginPlace::Effect(place) => format!("effect {} on {}", place + 1, quoted_name(&track.name)),
        }
    }

    fn plugin_of(self, track: &Track) -> Option<&PluginRef> {
        match self {
            PluginPlace::Instrument => track.instrument.as_ref(),
            PluginPlace::Effect(place) => track.effects.get(place),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlsOf {
    pub track: TrackId,
    pub place: PluginPlace,
    pub plugin: String,
    pub name: String,
    pub controls: Vec<PluginControl>,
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
    NoInstrument { track: String },
    NoEffect { track: String, effects: usize, asked: usize },
    NotRead { place: String },
}

impl fmt::Display for PluginControlsRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PluginControlsRefused::UnknownTrack { name, known } => write!(f, "there is no track named {}. The tracks are: {}.", quoted_name(name), quoted(known)),
            PluginControlsRefused::NoInstrument { track } => write!(f, "{} plays no instrument plugin, so it has no place 0.", quoted_name(track)),
            PluginControlsRefused::NoEffect { track, effects, asked } => {
                write!(f, "{} has {}, so it has no effect {asked}.", quoted_name(track), counted(*effects, "effect", "effects"))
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

fn value_named(control: &PluginControl) -> &str {
    let index = (control.value - control.least).round();
    (index >= 0.0).then(|| control.value_names.get(index as usize)).flatten().map_or("unknown", String::as_str)
}

fn with_unit(value: f32, unit: &str) -> String {
    if unit.is_empty() { number(value) } else { format!("{} {unit}", number(value)) }
}

fn control_line(control: &PluginControl, name: &str) -> String {
    if !control.value_names.is_empty() {
        return format!("{name}: one of {}, now {}\n", control.value_names.join(", "), value_named(control));
    }
    if control.unit == ON_OR_OFF {
        return format!("{name}: on or off, now {}\n", if control.value > 0.0 { "on" } else { "off" });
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

fn unnamed_said(unnamed: &[&PluginControl]) -> String {
    match unnamed.first() {
        None => String::new(),
        Some(first) => format!(
            "It also has {} whose names say nothing of what they do (such as {}), left out.\n",
            counted(unnamed.len(), "slot", "slots"),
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

fn track_asked<'a>(project: &'a Project, name: &str) -> Result<&'a Track, PluginControlsRefused> {
    project.tracks().iter().find(|track| track.name == name).ok_or_else(|| PluginControlsRefused::UnknownTrack {
        name: name.to_string(),
        known: project.tracks().iter().map(|track| track.name.clone()).collect(),
    })
}

fn plugin_asked<'a>(track: &'a Track, place: PluginPlace) -> Result<&'a PluginRef, PluginControlsRefused> {
    place.plugin_of(track).ok_or_else(|| match place {
        PluginPlace::Instrument => PluginControlsRefused::NoInstrument { track: track.name.clone() },
        PluginPlace::Effect(asked) => PluginControlsRefused::NoEffect { track: track.name.clone(), effects: track.effects.len(), asked: asked + 1 },
    })
}

impl PluginControls {
    fn of(&self, track: &Track, place: PluginPlace) -> Option<&ControlsOf> {
        let plugin = place.plugin_of(track)?;
        self.read.iter().find(|read| read.track == track.id && read.place == place && read.plugin == plugin.id)
    }

    pub fn listed(&self, project: &Project, asked: &PluginControlsAsked) -> Result<String, PluginControlsRefused> {
        let track = track_asked(project, &asked.track)?;
        let place = PluginPlace::asked(asked.place);
        plugin_asked(track, place)?;
        let said = place.on(track);
        let read = self.of(track, place).ok_or_else(|| PluginControlsRefused::NotRead { place: said.clone() })?;
        Ok(listing(read, &said, &asked.words))
    }

    pub fn in_words(&self, project: &Project) -> String {
        let lines: String = project
            .tracks()
            .iter()
            .flat_map(|track| places_of(track).filter_map(move |place| Some((track, place, self.of(track, place)?))))
            .map(|(track, place, read)| counted_line(read, &place.on(track)))
            .collect();
        if lines.is_empty() { String::new() } else { format!("{CONTEXT_HEADING}{lines}") }
    }
}

fn places_of(track: &Track) -> impl Iterator<Item = PluginPlace> + '_ {
    track.instrument.iter().map(|_| PluginPlace::Instrument).chain((0..track.effects.len()).map(PluginPlace::Effect))
}

fn counted_line(read: &ControlsOf, place: &str) -> String {
    let told = told(&read.controls);
    let unnamed = if told.unnamed.is_empty() { String::new() } else { format!(", and {}", counted(told.unnamed.len(), "unnamed slot", "unnamed slots")) };
    format!("{}, {place}: {}{unnamed}\n", quoted_name(&read.name), counted(told.named.len(), "control", "controls"))
}
