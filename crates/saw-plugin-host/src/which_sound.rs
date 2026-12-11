use std::collections::HashMap;
use std::fmt::{self, Write};
use std::ops::RangeInclusive;

use crate::found::Found;
use crate::plugin::{Frame, Parameter, Plugin, Preset, Refused};
use crate::sounds::{kind_words, named, yes_or_no};

pub const PROGRAMS_TRIED: RangeInclusive<u8> = 0..=5;
pub const SELECTORS_TRIED: usize = 4;
const SHOWN_AT_MOST: usize = 12;
const SHORTEST_RUN: usize = 4;
const SHORTEST_PIECE: usize = 2;
const LONGEST_PIECE_SHOWN: usize = 80;
const MARKS_AROUND_A_NAME: [char; 7] = ['<', '>', '"', '=', '&', '{', '}'];
const WORDS_FOR_A_SOUND: [&str; 7] = ["program", "preset", "patch", "sound", "instrument", "bank", "snapshot"];
const BINARY_PROPERTY_LIST: &[u8] = b"bplist00";
const TRAILER: usize = 32;
const OFFSET_SIZE_AT: usize = 6;
const OBJECT_COUNT_AT: usize = 8;
const OFFSET_TABLE_AT: usize = 24;
const TRAILER_NUMBER: usize = 8;
const LENGTH_FOLLOWS: usize = 0x0f;
const LOW_NIBBLE: u8 = 0x0f;
const HIGH_NIBBLE_SHIFT: u8 = 4;
const MOST_NESTED_LISTS: usize = 1;
const INTEGER: u8 = 0x1;
const DATA: u8 = 0x4;
const ASCII_STRING: u8 = 0x5;
const UTF16_STRING: u8 = 0x6;
const FRAMES_TO_TAKE_A_PROGRAM_CHANGE: usize = 64;

fn readable(character: char) -> bool {
    !character.is_control() && (character.is_ascii() || character.is_alphanumeric())
}

fn printable(byte: u8) -> bool {
    byte == b' ' || byte.is_ascii_graphic()
}

fn utf8_runs(bytes: &[u8]) -> Vec<(usize, String)> {
    let mut runs = Vec::new();
    let mut at = 0;
    for chunk in bytes.utf8_chunks() {
        let mut run = String::new();
        let mut started = at;
        for (offset, character) in chunk.valid().char_indices() {
            if readable(character) {
                if run.is_empty() {
                    started = at + offset;
                }
                run.push(character);
            } else {
                runs.push((started, std::mem::take(&mut run)));
            }
        }
        runs.push((started, run));
        at += chunk.valid().len() + chunk.invalid().len();
    }
    runs
}

fn wide_run_from(bytes: &[u8], start: usize) -> (String, usize) {
    let mut run = String::new();
    let mut at = start;
    while let Some(&byte) = bytes.get(at).filter(|byte| printable(**byte)) {
        run.push(char::from(byte));
        if bytes.get(at + 1) != Some(&0) {
            return (run, at + 1);
        }
        at += 2;
    }
    (run, at)
}

fn wide_runs(bytes: &[u8]) -> Vec<(usize, String)> {
    let mut runs = Vec::new();
    let mut at = 0;
    while at + 1 < bytes.len() {
        if printable(bytes[at]) && bytes[at + 1] == 0 {
            let (run, after) = wide_run_from(bytes, at);
            if run.chars().count() >= SHORTEST_RUN {
                runs.push((at, run));
                at = after;
                continue;
            }
        }
        at += 1;
    }
    runs
}

fn pieces_of(run: &str) -> impl Iterator<Item = String> + '_ {
    run.split(MARKS_AROUND_A_NAME).map(str::trim).filter(|piece| piece.chars().count() >= SHORTEST_PIECE).map(ToString::to_string)
}

fn scanned_text(state: &[u8]) -> Vec<String> {
    let mut runs: Vec<(usize, String)> = utf8_runs(state).into_iter().chain(wide_runs(state)).filter(|(_, run)| run.chars().count() >= SHORTEST_RUN).collect();
    runs.sort_by_key(|(at, _)| *at);
    runs.iter().flat_map(|(_, run)| pieces_of(run)).collect()
}

pub fn readable_text(state: &[u8]) -> Vec<String> {
    text_nested(state, 0)
}

fn text_nested(state: &[u8], nesting: usize) -> Vec<String> {
    let walked = (nesting <= MOST_NESTED_LISTS).then(|| binary_property_list_text(state, nesting)).flatten();
    walked.unwrap_or_else(|| scanned_text(state))
}

fn unsigned_at(bytes: &[u8], at: usize, size: usize) -> Option<usize> {
    let field = bytes.get(at..at.checked_add(size)?)?;
    (size <= size_of::<usize>()).then(|| field.iter().fold(0_usize, |value, byte| (value << 8) | usize::from(*byte)))
}

fn sized_object(bytes: &[u8], at: usize) -> Option<(u8, usize, usize)> {
    let marker = *bytes.get(at)?;
    let (kind, small_length) = (marker >> HIGH_NIBBLE_SHIFT, usize::from(marker & LOW_NIBBLE));
    if small_length != LENGTH_FOLLOWS {
        return Some((kind, small_length, at + 1));
    }
    let length_marker = *bytes.get(at + 1)?;
    let size = 1_usize.checked_shl(u32::from(length_marker & LOW_NIBBLE))?;
    (length_marker >> HIGH_NIBBLE_SHIFT == INTEGER).then_some(())?;
    Some((kind, unsigned_at(bytes, at + 2, size)?, at + 2 + size))
}

fn object_text(bytes: &[u8], at: usize, nesting: usize) -> Option<Vec<String>> {
    let (kind, length, start) = sized_object(bytes, at)?;
    let span = |units: usize| bytes.get(start..start.checked_add(length.checked_mul(units)?)?);
    match kind {
        DATA => Some(text_nested(span(1)?, nesting + 1)),
        ASCII_STRING => Some(pieces_of(&String::from_utf8_lossy(span(1)?)).collect()),
        UTF16_STRING => {
            let units: Vec<u16> = span(size_of::<u16>())?.as_chunks::<2>().0.iter().map(|pair| u16::from_be_bytes(*pair)).collect();
            Some(pieces_of(&String::from_utf16_lossy(&units)).collect())
        }
        _ => Some(Vec::new()),
    }
}

fn binary_property_list_text(bytes: &[u8], nesting: usize) -> Option<Vec<String>> {
    bytes.starts_with(BINARY_PROPERTY_LIST).then_some(())?;
    let trailer = bytes.get(bytes.len().checked_sub(TRAILER)?..)?;
    let offset_size = usize::from(trailer[OFFSET_SIZE_AT]).max(1);
    let objects = unsigned_at(trailer, OBJECT_COUNT_AT, TRAILER_NUMBER)?;
    let table = unsigned_at(trailer, OFFSET_TABLE_AT, TRAILER_NUMBER)?;
    (objects <= bytes.len()).then_some(())?;
    let mut text = Vec::new();
    for object in 0..objects {
        let at = unsigned_at(bytes, table.checked_add(object.checked_mul(offset_size)?)?, offset_size)?;
        text.extend(object_text(bytes, at, nesting)?);
    }
    Some(text)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextChange {
    pub went: Vec<String>,
    pub came: Vec<String>,
}

fn not_in(these: &[String], those: &[String]) -> Vec<String> {
    let mut left: HashMap<&str, usize> = HashMap::new();
    for piece in those {
        *left.entry(piece).or_default() += 1;
    }
    these
        .iter()
        .filter(|piece| match left.get_mut(piece.as_str()) {
            Some(count) if *count > 0 => {
                *count -= 1;
                false
            }
            _ => true,
        })
        .cloned()
        .collect()
}

pub fn text_change(before: &[String], after: &[String]) -> TextChange {
    TextChange { went: not_in(before, after), came: not_in(after, before) }
}

pub fn names_the_sound(text: &[String], name: &str) -> bool {
    let name = name.trim().to_lowercase();
    !name.is_empty() && text.iter().any(|piece| piece.to_lowercase().contains(&name))
}

pub fn looks_like_a_sound_selector(parameter: &Parameter) -> bool {
    let name = parameter.name.to_lowercase();
    WORDS_FOR_A_SOUND.iter().any(|word| name.contains(word))
}

pub fn another_value(parameter: &Parameter) -> f32 {
    let count = parameter.value_names.len();
    if count > 0 {
        let index = (parameter.value.clamp(parameter.least, parameter.most) - parameter.least).round() as usize % count;
        return parameter.least + ((index + 1) % count) as f32;
    }
    if parameter.value == parameter.least { parameter.most } else { parameter.least }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Moved {
    pub name: String,
    pub before: f32,
    pub after: f32,
}

pub fn parameters_moved(before: &[Parameter], after: &[Parameter]) -> Vec<Moved> {
    after
        .iter()
        .filter_map(|now| {
            let was = before.iter().find(|was| was.id == now.id)?;
            (was.value != now.value).then(|| Moved { name: now.name.clone(), before: was.value, after: now.value })
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub state: Vec<u8>,
    pub parameters: Vec<Parameter>,
    pub present: Option<Preset>,
}

pub fn look(plugin: &dyn Plugin) -> Result<Look, Refused> {
    Ok(Look { state: plugin.state()?, parameters: plugin.parameters(), present: plugin.present_preset() })
}

#[derive(Debug, Clone, PartialEq)]
pub enum Tried {
    PutBack,
    Parameter { name: String, value: f32 },
    Program(u8),
}

impl fmt::Display for Tried {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Tried::PutBack => write!(f, "Your sound put back, nothing else done"),
            Tried::Parameter { name, value } => write!(f, "Setting {name} to {value}"),
            Tried::Program(program) => write!(f, "Program change {program}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub state_changed: bool,
    pub present: Option<Preset>,
    pub came: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Attempt {
    pub tried: Tried,
    pub outcome: Result<Outcome, String>,
}

fn observed(plugin: &dyn Plugin, from: &[u8]) -> Result<Outcome, Refused> {
    let state = plugin.state()?;
    let came = text_change(&readable_text(from), &readable_text(&state)).came;
    Ok(Outcome { state_changed: state != from, present: plugin.present_preset(), came })
}

fn put_back(plugin: &mut dyn Plugin, from: &[u8], settle: &mut dyn FnMut(&dyn Plugin)) -> Result<(), Refused> {
    plugin.set_state(from)?;
    settle(&*plugin);
    Ok(())
}

fn parameter_set(plugin: &mut dyn Plugin, from: &[u8], parameter: &Parameter, value: f32, settle: &mut dyn FnMut(&dyn Plugin)) -> Result<Outcome, Refused> {
    put_back(plugin, from, settle)?;
    plugin.set_parameter(parameter.id, value)?;
    settle(&*plugin);
    observed(plugin, from)
}

fn program_changed(plugin: &mut dyn Plugin, from: &[u8], program: u8, settle: &mut dyn FnMut(&dyn Plugin)) -> Result<Outcome, Refused> {
    put_back(plugin, from, settle)?;
    plugin.change_program(program)?;
    plugin.render(&[], &mut [Frame::SILENCE; FRAMES_TO_TAKE_A_PROGRAM_CHANGE]);
    settle(&*plugin);
    observed(plugin, from)
}

pub fn attempts(plugin: &mut dyn Plugin, from: &[u8], selectors: &[Parameter], settle: &mut dyn FnMut(&dyn Plugin)) -> Vec<Attempt> {
    let baseline = put_back(plugin, from, settle).and_then(|()| observed(plugin, from)).map_err(|refused| refused.0);
    let mut tried = vec![Attempt { tried: Tried::PutBack, outcome: baseline }];
    for parameter in selectors {
        let value = another_value(parameter);
        let outcome = parameter_set(plugin, from, parameter, value, settle).map_err(|refused| refused.0);
        tried.push(Attempt { tried: Tried::Parameter { name: parameter.name.clone(), value }, outcome });
    }
    for program in PROGRAMS_TRIED {
        let outcome = program_changed(plugin, from, program, settle).map_err(|refused| refused.0);
        tried.push(Attempt { tried: Tried::Program(program), outcome });
    }
    let _put_back_as_well_as_it_can_be = put_back(plugin, from, settle);
    tried
}

#[derive(Debug, Clone, PartialEq)]
pub struct Findings {
    pub found: Found,
    pub before: Look,
    pub after: Look,
    pub typed: String,
    pub attempts: Vec<Attempt>,
}

fn shown(piece: &str) -> String {
    let cut: String = piece.chars().take(LONGEST_PIECE_SHOWN).collect();
    let more = if cut.len() < piece.len() { "…" } else { "" };
    format!("\"{cut}{more}\"")
}

fn quoted_list(pieces: &[String]) -> String {
    if pieces.is_empty() {
        return "none".to_string();
    }
    let listed: Vec<String> = pieces.iter().take(SHOWN_AT_MOST).map(|piece| shown(piece)).collect();
    let more = pieces.len().saturating_sub(SHOWN_AT_MOST);
    if more > 0 { format!("{} and {more} more", listed.join(", ")) } else { listed.join(", ") }
}

fn lines(text: &mut String, shown_lines: impl ExactSizeIterator<Item = String>) {
    let count = shown_lines.len();
    for line in shown_lines.take(SHOWN_AT_MOST) {
        let _writing_to_a_string_cannot_fail = writeln!(text, "    {line}");
    }
    if count > SHOWN_AT_MOST {
        let _writing_to_a_string_cannot_fail = writeln!(text, "    and {} more", count - SHOWN_AT_MOST);
    }
}

fn outcome_words(outcome: &Result<Outcome, String>) -> String {
    match outcome {
        Ok(outcome) => format!(
            "saved state changed: {}; present preset now: {}; text that came: {}",
            yes_or_no(outcome.state_changed),
            named(outcome.present.as_ref()),
            quoted_list(&outcome.came)
        ),
        Err(refused) => format!("refused: {refused}"),
    }
}

fn parameter_line(parameter: &Parameter) -> String {
    let names = if parameter.value_names.is_empty() { String::new() } else { format!(" ({})", parameter.value_names.join(", ")) };
    format!("{}  {} = {}{names}", parameter.id, parameter.name, parameter.value)
}

fn text_section(text: &mut String, findings: &Findings) {
    let (before, after) = (readable_text(&findings.before.state), readable_text(&findings.after.state));
    let change = text_change(&before, &after);
    let _writing_to_a_string_cannot_fail = write!(
        text,
        "1. The saved state's readable text\n  Before your pick: {} bytes, {} pieces of text\n  After your pick: {} bytes, {} pieces of text\n  Saved state changed: {}\n  Text that went: {}\n  Text that came: {}\n",
        findings.before.state.len(),
        before.len(),
        findings.after.state.len(),
        after.len(),
        yes_or_no(findings.before.state != findings.after.state),
        quoted_list(&change.went),
        quoted_list(&change.came)
    );
    let typed = findings.typed.trim();
    if !typed.is_empty() {
        let _writing_to_a_string_cannot_fail = writeln!(
            text,
            "  The name you typed, \"{typed}\", is in the saved state: {} (before your pick: {})",
            yes_or_no(names_the_sound(&after, typed)),
            yes_or_no(names_the_sound(&before, typed))
        );
    }
    let _writing_to_a_string_cannot_fail = writeln!(
        text,
        "  Present preset before: {}\n  Present preset after: {}",
        named(findings.before.present.as_ref()),
        named(findings.after.present.as_ref())
    );
}

fn attempt_lines<'a>(text: &mut String, attempts: impl Iterator<Item = &'a Attempt>) {
    for attempt in attempts {
        let _writing_to_a_string_cannot_fail = writeln!(text, "  {}: {}", attempt.tried, outcome_words(&attempt.outcome));
    }
}

fn is_a_parameter(attempt: &&Attempt) -> bool {
    matches!(attempt.tried, Tried::Parameter { .. })
}

fn is_a_program(attempt: &&Attempt) -> bool {
    matches!(attempt.tried, Tried::Program(_))
}

fn is_the_baseline(attempt: &&Attempt) -> bool {
    attempt.tried == Tried::PutBack
}

fn parameter_section(text: &mut String, findings: &Findings) {
    let parameters = &findings.after.parameters;
    if parameters.is_empty() {
        let _writing_to_a_string_cannot_fail = writeln!(text, "2. The plugin's parameters: none in global scope");
    } else {
        let selectors: Vec<&Parameter> = parameters.iter().filter(|parameter| looks_like_a_sound_selector(parameter)).collect();
        let tried_only = if selectors.len() > SELECTORS_TRIED { format!(" (the first {SELECTORS_TRIED} are tried)") } else { String::new() };
        let _writing_to_a_string_cannot_fail = writeln!(text, "2. The plugin's parameters: {}\n  Look like a sound selector: {}{tried_only}", parameters.len(), selectors.len());
        lines(text, selectors.iter().map(|parameter| parameter_line(parameter)).collect::<Vec<_>>().into_iter());
        let moved = parameters_moved(&findings.before.parameters, parameters);
        let _writing_to_a_string_cannot_fail = writeln!(text, "  Changed by your pick: {}", moved.len());
        lines(text, moved.iter().map(|moved| format!("{}: {} -> {}", moved.name, moved.before, moved.after)).collect::<Vec<_>>().into_iter());
    }
    attempt_lines(text, findings.attempts.iter().filter(is_a_parameter));
}

pub fn report(findings: &Findings) -> String {
    let found = &findings.found;
    let mut text = format!("{} by {} ({}), {}\n\n", found.name, found.maker, found.id, kind_words(found.kind));
    text_section(&mut text, findings);
    attempt_lines(&mut text, findings.attempts.iter().filter(is_the_baseline));
    text.push('\n');
    parameter_section(&mut text, findings);
    text.push_str("\n3. MIDI program change, each sent from the state you left\n");
    attempt_lines(&mut text, findings.attempts.iter().filter(is_a_program));
    text
}
