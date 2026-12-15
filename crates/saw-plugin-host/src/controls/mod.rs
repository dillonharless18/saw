mod controllers;
mod probing;

use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::fmt::Write;

use crate::found::Found;
use crate::plugin::{Frame, ON_OR_OFF, Parameter};
use crate::sounds::{kind_words, yes_or_no};
use crate::which_sound::another_value;

pub use controllers::{CONTROLLERS_PROBED, ControllerTried, ControllersProbe, controllers_report, probe_controllers};
pub use probing::{Setter, Settle, probe, test_sound};

pub const CONTROLS_TRIED: usize = 4;
pub const LISTED_AT_MOST: usize = 24;
const NAMELESS_SHOWN_AT_MOST: usize = 6;
const WORDS_THAT_NAME_NOTHING: [&str; 13] =
    ["", "param", "parameter", "performance parameter", "automation", "auto", "macro", "control", "ctrl", "cc", "slot", "unassigned", "p"];
pub const TEST_SECONDS: usize = 2;
const TEST_BLOCK_FRAMES: usize = 500;
const TEST_BLOCKS: usize = TEST_SECONDS * TEST_SAMPLE_RATE as usize / TEST_BLOCK_FRAMES;
const TEST_TONE_HZ: f32 = 220.0;
const TEST_TONE_LEVEL: f32 = 0.25;
const TEST_SAMPLE_RATE: f32 = 48_000.0;
const HEARD_DIFFERENCE: f32 = 1.0e-4;
const OVER_WHAT_VARIES_BY_ITSELF: f32 = 4.0;
const SHOWN_DECIMALS: f32 = 100.0;

pub fn says_what_it_does(name: &str) -> bool {
    let words: String = name.chars().filter(|character| !character.is_ascii_digit() && !matches!(character, '#' | '_' | '-' | '.' | ':')).collect();
    !WORDS_THAT_NAME_NOTHING.contains(&words.trim().to_lowercase().as_str())
}

fn number_small(value: f32) -> String {
    format!("{value:.6}")
}

fn number(value: f32) -> String {
    format!("{}", (value * SHOWN_DECIMALS).round() / SHOWN_DECIMALS)
}

fn with_unit(value: f32, unit: &str) -> String {
    match unit {
        "" => number(value),
        ON_OR_OFF => (if value > 0.0 { "on" } else { "off" }).to_string(),
        _ => format!("{} {unit}", number(value)),
    }
}

fn value_named(parameter: &Parameter) -> Option<&str> {
    let index = (parameter.value - parameter.least).round();
    (index >= 0.0).then(|| parameter.value_names.get(index as usize)).flatten().map(String::as_str)
}

pub fn names_for_claude(parameters: &[Parameter]) -> Vec<String> {
    let mut times_named: BTreeMap<&str, usize> = BTreeMap::new();
    for parameter in parameters {
        *times_named.entry(&parameter.name).or_default() += 1;
    }
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    parameters
        .iter()
        .map(|parameter| {
            let count = seen.entry(&parameter.name).or_default();
            *count += 1;
            if times_named[parameter.name.as_str()] > 1 { format!("{} {count}", parameter.name) } else { parameter.name.clone() }
        })
        .collect()
}

pub fn line_for_claude(parameter: &Parameter) -> String {
    let name = &parameter.name;
    if !parameter.value_names.is_empty() {
        let now = value_named(parameter).unwrap_or("unknown");
        return format!("{name}: one of {}, now {now}", parameter.value_names.join(", "));
    }
    if parameter.unit == ON_OR_OFF {
        return format!("{name}: on or off, now {}", with_unit(parameter.value, ON_OR_OFF));
    }
    format!("{name}: {} to {}, now {}", number(parameter.least), with_unit(parameter.most, &parameter.unit), number(parameter.value))
}

pub fn settable(parameters: &[Parameter]) -> Vec<Parameter> {
    let writable: Vec<Parameter> = parameters.iter().filter(|parameter| parameter.writable).cloned().collect();
    writable.iter().zip(names_for_claude(&writable)).map(|(parameter, name)| Parameter { name, ..parameter.clone() }).collect()
}

pub fn named_for_claude<'a>(parameters: &'a [Parameter], name: &str) -> Option<&'a Parameter> {
    let told = names_for_claude(parameters);
    parameters.iter().zip(&told).find(|(_, told)| told.eq_ignore_ascii_case(name)).map(|(parameter, _)| parameter)
}

pub fn listing_for_claude(parameters: &[Parameter]) -> String {
    settable(parameters).iter().map(|parameter| line_for_claude(parameter) + "\n").collect()
}

pub fn worth_trying(parameters: &[Parameter]) -> Vec<Parameter> {
    parameters
        .iter()
        .filter(|parameter| parameter.writable && parameter.least < parameter.most && says_what_it_does(&parameter.name))
        .take(CONTROLS_TRIED)
        .cloned()
        .collect()
}

pub fn sweep(control: &Parameter, steps: u32) -> Vec<f32> {
    let steps = steps.max(1);
    let other = another_value(control);
    (0..=steps).chain((0..steps).rev()).map(|step| control.value + (other - control.value) * step as f32 / steps as f32).collect()
}

pub fn difference(one: &[Frame], other: &[Frame]) -> f32 {
    if one.len() != other.len() {
        return f32::INFINITY;
    }
    let squared: f32 = one.iter().zip(other).map(|(a, b)| (a.left - b.left).powi(2) + (a.right - b.right).powi(2)).sum();
    (squared / (2 * one.len().max(1)) as f32).sqrt()
}

pub fn sound_changed(difference: f32, varies_by_itself: f32) -> bool {
    difference > HEARD_DIFFERENCE.max(varies_by_itself * OVER_WHAT_VARIES_BY_ITSELF)
}

pub(crate) fn tone_into(block: &mut [Frame], first_frame: usize) {
    for (at, frame) in block.iter_mut().enumerate() {
        let sample = TEST_TONE_LEVEL * (TAU * TEST_TONE_HZ * (first_frame + at) as f32 / TEST_SAMPLE_RATE).sin();
        *frame = Frame { left: sample, right: sample };
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub state_changed: bool,
    pub sound_changed: bool,
    pub heard: bool,
    pub reads_back: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tried {
    pub name: String,
    pub unit: String,
    pub from: f32,
    pub to: f32,
    pub outcome: Result<Outcome, String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Probe {
    pub varies_by_itself: f32,
    pub tried: Vec<Tried>,
    pub refused: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Findings {
    pub found: Found,
    pub parameters: Vec<Parameter>,
    pub announced: Probe,
    pub unannounced: Probe,
    pub all_listed: bool,
}

fn units_tally(parameters: &[Parameter]) -> String {
    let mut tally: BTreeMap<&str, usize> = BTreeMap::new();
    for parameter in parameters {
        let unit = if !parameter.value_names.is_empty() { "named values" } else if parameter.unit.is_empty() { "no unit" } else { &parameter.unit };
        *tally.entry(unit).or_default() += 1;
    }
    tally.iter().map(|(unit, count)| format!("{count} {unit}")).collect::<Vec<_>>().join(", ")
}

fn offered_section(text: &mut String, parameters: &[Parameter], writable: &[Parameter]) {
    let named = parameters.iter().filter(|parameter| says_what_it_does(&parameter.name)).count();
    let _writing_to_a_string_cannot_fail = writeln!(text, "1. Controls offered to the host\nControls: {}, of which SAW may set {}", parameters.len(), writable.len());
    let _writing_to_a_string_cannot_fail = writeln!(text, "Names that say what they do: {named} of {}", parameters.len());
    let repeated = names_for_claude(writable).iter().zip(writable).filter(|(told, parameter)| **told != parameter.name).count();
    if repeated > 0 {
        let _writing_to_a_string_cannot_fail = writeln!(text, "Controls sharing a name with another, numbered for Claude: {repeated}");
    }
    let nameless: Vec<&str> = parameters.iter().map(|parameter| parameter.name.as_str()).filter(|name| !says_what_it_does(name)).take(NAMELESS_SHOWN_AT_MOST).collect();
    if !nameless.is_empty() {
        let _writing_to_a_string_cannot_fail = writeln!(text, "Names that don't, for example: {}", nameless.iter().map(|name| format!("{name:?}")).collect::<Vec<_>>().join(", "));
    }
    if !parameters.is_empty() {
        let _writing_to_a_string_cannot_fail = writeln!(text, "Units: {}", units_tally(parameters));
    }
}

fn settable_section(text: &mut String, writable: &[Parameter], shown_at_most: usize) {
    let listing = listing_for_claude(writable);
    let lines: Vec<&str> = listing.lines().collect();
    let shown = lines.len().min(shown_at_most);
    let _writing_to_a_string_cannot_fail = writeln!(text, "\n2. The settable controls as Claude would read them ({} characters in all)", listing.chars().count());
    for line in &lines[..shown] {
        let _writing_to_a_string_cannot_fail = writeln!(text, "  {line}");
    }
    if shown < lines.len() {
        let _writing_to_a_string_cannot_fail = writeln!(text, "  … and {} more (run again with --all to see them)", lines.len() - shown);
    }
}

fn probe_lines(text: &mut String, probe: &Probe) {
    if let Some(refused) = &probe.refused {
        let _writing_to_a_string_cannot_fail = writeln!(text, "  Nothing tried: the plugin would not take its own state back ({refused}).");
        return;
    }
    if probe.tried.is_empty() {
        let _writing_to_a_string_cannot_fail = writeln!(text, "  Nothing tried: no settable control with a name that says what it does.");
        return;
    }
    let _writing_to_a_string_cannot_fail = writeln!(text, "  The same notes, played twice with nothing changed, differ by {} (a change must differ by {OVER_WHAT_VARIES_BY_ITSELF} times that)", number_small(probe.varies_by_itself));
    for tried in &probe.tried {
        let _writing_to_a_string_cannot_fail = write!(text, "  {} from {} to {}: ", tried.name, with_unit(tried.from, &tried.unit), with_unit(tried.to, &tried.unit));
        match &tried.outcome {
            Ok(outcome) => {
                let _writing_to_a_string_cannot_fail = writeln!(
                    text,
                    "reads back {}, saved state changed: {}, sound changed in {TEST_SECONDS} s of a note: {}, heard by listeners (what a window listens for): {}",
                    with_unit(outcome.reads_back, &tried.unit),
                    yes_or_no(outcome.state_changed),
                    yes_or_no(outcome.sound_changed),
                    yes_or_no(outcome.heard)
                );
            }
            Err(refused) => {
                let _writing_to_a_string_cannot_fail = writeln!(text, "refused: {refused}");
            }
        }
    }
}

pub fn report(findings: &Findings) -> String {
    let found = &findings.found;
    let mut text = format!("{} by {} ({}), {}\n\n", found.name, found.maker, found.id, kind_words(found.kind));
    let writable: Vec<Parameter> = findings.parameters.iter().filter(|parameter| parameter.writable).cloned().collect();
    offered_section(&mut text, &findings.parameters, &writable);
    settable_section(&mut text, &writable, if findings.all_listed { usize::MAX } else { LISTED_AT_MOST });
    text.push_str("\n3. Set from SAW as a window sets them (announced), each from the state it loaded with\n");
    probe_lines(&mut text, &findings.announced);
    text.push_str("\n4. Set from SAW without announcing it, for comparison\n");
    probe_lines(&mut text, &findings.unannounced);
    text
}
