use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::fmt::Write;

use crate::found::Found;
use crate::plugin::{Frame, NoteAt, NoteEvent, Parameter, Plugin, Refused};
use crate::sounds::{kind_words, yes_or_no};
use crate::which_sound::another_value;

pub const CONTROLS_TRIED: usize = 4;
pub const LISTED_AT_MOST: usize = 24;
const NAMELESS_SHOWN_AT_MOST: usize = 6;
const WORDS_THAT_NAME_NOTHING: [&str; 13] =
    ["", "param", "parameter", "performance parameter", "automation", "auto", "macro", "control", "ctrl", "cc", "slot", "unassigned", "p"];
const TEST_SECONDS: usize = 2;
const TEST_BLOCK_FRAMES: usize = 500;
const TEST_BLOCKS: usize = TEST_SECONDS * TEST_SAMPLE_RATE as usize / TEST_BLOCK_FRAMES;
const TEST_PITCH: u8 = 60;
const TEST_VELOCITY: u8 = 100;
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

const ON_OR_OFF: &str = "on or off";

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
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    let repeated = |name: &str| parameters.iter().filter(|parameter| parameter.name == name).count() > 1;
    parameters
        .iter()
        .map(|parameter| {
            let count = seen.entry(&parameter.name).or_default();
            *count += 1;
            if repeated(&parameter.name) { format!("{} {count}", parameter.name) } else { parameter.name.clone() }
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

pub fn listing_for_claude(parameters: &[Parameter]) -> String {
    let writable: Vec<Parameter> = parameters.iter().filter(|parameter| parameter.writable).cloned().collect();
    writable
        .iter()
        .zip(names_for_claude(&writable))
        .map(|(parameter, name)| line_for_claude(&Parameter { name, ..parameter.clone() }) + "\n")
        .collect()
}

pub fn worth_trying(parameters: &[Parameter]) -> Vec<Parameter> {
    parameters
        .iter()
        .filter(|parameter| parameter.writable && parameter.least < parameter.most && says_what_it_does(&parameter.name))
        .take(CONTROLS_TRIED)
        .cloned()
        .collect()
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

fn tone_into(block: &mut [Frame], first_frame: usize) {
    for (at, frame) in block.iter_mut().enumerate() {
        let sample = TEST_TONE_LEVEL * (TAU * TEST_TONE_HZ * (first_frame + at) as f32 / TEST_SAMPLE_RATE).sin();
        *frame = Frame { left: sample, right: sample };
    }
}

pub fn test_sound(plugin: &mut dyn Plugin) -> Vec<Frame> {
    plugin.reset();
    let mut heard = Vec::with_capacity(TEST_BLOCKS * TEST_BLOCK_FRAMES);
    let mut block = [Frame::SILENCE; TEST_BLOCK_FRAMES];
    for at in 0..TEST_BLOCKS {
        tone_into(&mut block, at * TEST_BLOCK_FRAMES);
        let notes = if at == 0 { vec![NoteAt { frame: 0, event: NoteEvent::On { pitch: TEST_PITCH, velocity: TEST_VELOCITY } }] } else { Vec::new() };
        plugin.render(&notes, &mut block);
        heard.extend_from_slice(&block);
    }
    plugin.render(&[NoteAt { frame: 0, event: NoteEvent::Off { pitch: TEST_PITCH } }], &mut block);
    heard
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
}

pub type Setter<'a> = &'a mut dyn FnMut(&mut dyn Plugin, u32, f32) -> Result<(), Refused>;
pub type Settle<'a> = &'a mut dyn FnMut(&dyn Plugin);

fn put_back(plugin: &mut dyn Plugin, from: &[u8], settle: Settle) -> Result<(), Refused> {
    plugin.set_state(from)?;
    settle(&*plugin);
    let _put_back_is_not_the_change_tried = plugin.edits();
    Ok(())
}

struct Baseline {
    heard: Vec<Frame>,
    varies_by_itself: f32,
}

fn set_and_observe(plugin: &mut dyn Plugin, from: &[u8], baseline: &Baseline, parameter: &Parameter, to: f32, set: Setter, settle: Settle) -> Result<Outcome, Refused> {
    put_back(plugin, from, settle)?;
    set(plugin, parameter.id, to)?;
    settle(&*plugin);
    let heard = !plugin.edits().is_empty();
    let state_changed = plugin.state()? != from;
    let reads_back = plugin.parameters().iter().find(|read| read.id == parameter.id).map_or(f32::NAN, |read| read.value);
    let sound_changed = sound_changed(difference(&baseline.heard, &test_sound(plugin)), baseline.varies_by_itself);
    Ok(Outcome { state_changed, sound_changed, heard, reads_back })
}

pub fn probe(plugin: &mut dyn Plugin, from: &[u8], chosen: &[Parameter], set: Setter, settle: Settle) -> Probe {
    let baseline = put_back(plugin, from, settle).map(|()| (test_sound(plugin), test_sound(plugin)));
    let Ok((before, again)) = baseline else { return Probe { varies_by_itself: f32::INFINITY, tried: Vec::new() } };
    let baseline = Baseline { varies_by_itself: difference(&before, &again), heard: before };
    let tried = chosen
        .iter()
        .map(|parameter| {
            let to = another_value(parameter);
            let outcome = set_and_observe(plugin, from, &baseline, parameter, to, set, settle).map_err(|refused| refused.0);
            Tried { name: parameter.name.clone(), unit: parameter.unit.clone(), from: parameter.value, to, outcome }
        })
        .collect();
    let _the_probe_leaves_the_plugin_as_it_found_it = put_back(plugin, from, settle);
    Probe { varies_by_itself: baseline.varies_by_itself, tried }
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

fn offered_section(text: &mut String, findings: &Findings) {
    let parameters = &findings.parameters;
    let writable: Vec<_> = parameters.iter().filter(|parameter| parameter.writable).cloned().collect();
    let named = parameters.iter().filter(|parameter| says_what_it_does(&parameter.name)).count();
    let _ = writeln!(text, "1. Controls offered to the host\nControls: {}, of which SAW may set {}", parameters.len(), writable.len());
    let _ = writeln!(text, "Names that say what they do: {named} of {}", parameters.len());
    let repeated = names_for_claude(parameters).iter().zip(parameters).filter(|(told, parameter)| **told != parameter.name).count();
    if repeated > 0 {
        let _ = writeln!(text, "Controls sharing a name with another, numbered for Claude: {repeated}");
    }
    let nameless: Vec<&str> = parameters.iter().map(|parameter| parameter.name.as_str()).filter(|name| !says_what_it_does(name)).take(NAMELESS_SHOWN_AT_MOST).collect();
    if !nameless.is_empty() {
        let _ = writeln!(text, "Names that don't, for example: {}", nameless.iter().map(|name| format!("{name:?}")).collect::<Vec<_>>().join(", "));
    }
    if !parameters.is_empty() {
        let _ = writeln!(text, "Units: {}", units_tally(parameters));
    }
    let listing = listing_for_claude(&writable);
    let lines: Vec<&str> = listing.lines().collect();
    let shown = if findings.all_listed { lines.len() } else { lines.len().min(LISTED_AT_MOST) };
    let _ = writeln!(text, "\n2. The settable controls as Claude would read them ({} characters in all)", listing.chars().count());
    for line in &lines[..shown] {
        let _ = writeln!(text, "  {line}");
    }
    if shown < lines.len() {
        let _ = writeln!(text, "  … and {} more (run again with --all to see them)", lines.len() - shown);
    }
}

fn probe_lines(text: &mut String, probe: &Probe) {
    if probe.tried.is_empty() {
        let _ = writeln!(text, "  Nothing tried: no settable control with a name that says what it does.");
        return;
    }
    let _ = writeln!(text, "  The same notes, played twice with nothing changed, differ by {} (a change must differ by {OVER_WHAT_VARIES_BY_ITSELF} times that)", number_small(probe.varies_by_itself));
    for tried in &probe.tried {
        let _ = write!(text, "  {} from {} to {}: ", tried.name, with_unit(tried.from, &tried.unit), with_unit(tried.to, &tried.unit));
        match &tried.outcome {
            Ok(outcome) => {
                let _ = writeln!(
                    text,
                    "reads back {}, saved state changed: {}, sound changed in {TEST_SECONDS} s of a note: {}, heard by listeners (a window follows): {}",
                    with_unit(outcome.reads_back, &tried.unit),
                    yes_or_no(outcome.state_changed),
                    yes_or_no(outcome.sound_changed),
                    yes_or_no(outcome.heard)
                );
            }
            Err(refused) => {
                let _ = writeln!(text, "refused: {refused}");
            }
        }
    }
}

pub fn report(findings: &Findings) -> String {
    let found = &findings.found;
    let mut text = format!("{} by {} ({}), {}\n\n", found.name, found.maker, found.id, kind_words(found.kind));
    offered_section(&mut text, findings);
    text.push_str("\n3. Set from SAW as a window sets them (announced), each from the state it loaded with\n");
    probe_lines(&mut text, &findings.announced);
    text.push_str("\n4. Set from SAW without announcing it, for comparison\n");
    probe_lines(&mut text, &findings.unannounced);
    text
}
