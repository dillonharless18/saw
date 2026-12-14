use std::fmt::{self, Write};

use crate::controls::says_what_it_does;
use crate::found::Found;
use crate::plugin::{Parameter, Preset};
use crate::property_list::{DATA, Layout, data_object, layout, sized_object, with_object_replaced};
use crate::sounds::{kind_words, yes_or_no};
use crate::which_sound::{Look, lines, names_the_sound, quoted_list, readable_text, text_change};

const LEAST_CONTEXT: usize = 4;
const MOST_CONTEXT: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Renamed {
    pub id: u32,
    pub was: String,
    pub now: String,
}

pub fn slots_renamed(before: &[Parameter], after: &[Parameter]) -> Vec<Renamed> {
    after
        .iter()
        .filter_map(|now| {
            let was = before.iter().find(|was| was.id == now.id).map_or("", |was| was.name.as_str());
            (was != now.name).then(|| Renamed { id: now.id, was: was.to_string(), now: now.name.clone() })
        })
        .collect()
}

struct DataAt {
    at: usize,
    starts: usize,
    ends: usize,
}

fn data_numbered(state: &[u8], layout: &Layout, index: usize) -> Option<DataAt> {
    let at = *layout.offsets.get(index)?;
    let (kind, length, starts) = sized_object(state, at)?;
    let ends = starts.checked_add(length).filter(|ends| *ends <= state.len())?;
    (kind == DATA).then_some(DataAt { at, starts, ends })
}

fn largest_data_index(state: &[u8], layout: &Layout) -> Option<usize> {
    (0..layout.offsets.len()).filter_map(|index| Some((index, data_numbered(state, layout, index)?))).max_by_key(|(_, data)| data.ends - data.starts).map(|(index, _)| index)
}

fn own_index(state: &[u8]) -> Option<usize> {
    layout(state).and_then(|layout| largest_data_index(state, &layout))
}

fn own_data_numbered(state: &[u8], index: Option<usize>) -> Option<&[u8]> {
    let Some(layout) = layout(state) else { return Some(state) };
    let data = data_numbered(state, &layout, index?)?;
    Some(&state[data.starts..data.ends])
}

fn with_data_numbered(state: &[u8], index: Option<usize>, own: &[u8]) -> Option<Vec<u8>> {
    let Some(layout) = layout(state) else { return Some(own.to_vec()) };
    let data = data_numbered(state, &layout, index?)?;
    with_object_replaced(state, &layout, data.at, data.ends, &data_object(own))
}

pub fn own_data(state: &[u8]) -> &[u8] {
    own_data_numbered(state, own_index(state)).unwrap_or(state)
}

pub fn with_own_data(state: &[u8], own: &[u8]) -> Option<Vec<u8>> {
    with_data_numbered(state, own_index(state), own)
}

pub fn first_assigned(before: &[Parameter], after: &[Parameter]) -> Option<Parameter> {
    let renamed = slots_renamed(before, after).into_iter().next()?;
    after.iter().find(|parameter| parameter.id == renamed.id).cloned()
}

pub fn another_preset(presets: &[Preset], present: Option<&Preset>) -> Option<Preset> {
    presets.iter().find(|preset| Some(preset.number) != present.map(|present| present.number)).cloned()
}

pub fn picked_another(left_as: &Look, now: Look) -> Option<Look> {
    (now.state != left_as.state).then_some(now)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unplaced {
    NoChange,
    NotFound,
    NotUnique,
    Unwritable,
    Elsewhere,
}

impl fmt::Display for Unplaced {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Unplaced::NoChange => "assigning changed nothing in the plugin's own data",
            Unplaced::NotFound => "the bytes around the change are not in that state",
            Unplaced::NotUnique => "the bytes around the change are in that state more than once, however many are taken",
            Unplaced::Unwritable => "that state could not be written back as a property list",
            Unplaced::Elsewhere => "the plugin's own data is not in the same place in that state's property list",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    pub state: Vec<u8>,
    pub context: usize,
    pub went: usize,
    pub came: usize,
}

fn common_prefix(one: &[u8], other: &[u8]) -> usize {
    one.iter().zip(other).take_while(|(a, b)| a == b).count()
}

fn common_suffix(one: &[u8], other: &[u8], prefix: usize) -> usize {
    let room = one.len().min(other.len()) - prefix;
    one.iter().rev().zip(other.iter().rev()).take(room).take_while(|(a, b)| a == b).count()
}

fn places(within: &[u8], needle: &[u8]) -> Vec<usize> {
    within.windows(needle.len()).enumerate().filter(|(_, window)| *window == needle).map(|(at, _)| at).take(2).collect()
}

pub fn transplanted(base: &[u8], before: &[u8], after: &[u8]) -> Result<Placed, Unplaced> {
    let index = own_index(before);
    let was = own_data_numbered(before, index).unwrap_or(before);
    let now = own_data_numbered(after, index).ok_or(Unplaced::Elsewhere)?;
    let into = own_data_numbered(base, index).ok_or(Unplaced::Elsewhere)?;
    if was == now {
        return Err(Unplaced::NoChange);
    }
    let prefix = common_prefix(was, now);
    let suffix = common_suffix(was, now, prefix);
    let (went, came) = (&was[prefix..was.len() - suffix], &now[prefix..now.len() - suffix]);
    for context in LEAST_CONTEXT..=MOST_CONTEXT {
        let left = &was[prefix.saturating_sub(context)..prefix];
        let right = &was[was.len() - suffix..][..context.min(suffix)];
        let needle = [left, went, right].concat();
        if needle.is_empty() {
            return Err(Unplaced::NotFound);
        }
        match places(into, &needle).as_slice() {
            [] => return Err(Unplaced::NotFound),
            [at] => {
                let from = at + left.len();
                let own = [&into[..from], came, &into[from + went.len()..]].concat();
                let state = with_data_numbered(base, index, &own).ok_or(Unplaced::Unwritable)?;
                return Ok(Placed { state, context, went: went.len(), came: came.len() });
            }
            _ if left.len() < context && right.len() < context => break,
            _ => {}
        }
    }
    Err(Unplaced::NotUnique)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotWritten {
    Unplaced(Unplaced),
    Refused(String),
}

impl fmt::Display for NotWritten {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NotWritten::Unplaced(unplaced) => write!(f, "not placed: {unplaced}"),
            NotWritten::Refused(refused) => write!(f, "refused: {refused}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    pub into: String,
    pub context: usize,
    pub went: usize,
    pub came: usize,
    pub renamed: Vec<Renamed>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Reloaded {
    pub as_loaded: Vec<Parameter>,
    pub with_state: Vec<Parameter>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Findings {
    pub found: Found,
    pub typed: String,
    pub before: Look,
    pub after: Look,
    pub reloaded: Result<Reloaded, String>,
    pub written: Result<Written, NotWritten>,
    pub swept: Option<String>,
    pub other_sound: Option<Look>,
}

fn renamed_lines(text: &mut String, renamed: &[Renamed]) {
    renamed_lines_as(text, "Controls renamed", renamed);
}

fn renamed_lines_as(text: &mut String, heading: &str, renamed: &[Renamed]) {
    let _writing_to_a_string_cannot_fail = writeln!(text, "  {heading}: {}", renamed.len());
    lines(
        text,
        renamed
            .iter()
            .map(|renamed| format!("{}: \"{}\" -> \"{}\" (says what it does: {})", renamed.id, renamed.was, renamed.now, yes_or_no(says_what_it_does(&renamed.now))))
    );
}

fn changed_section(text: &mut String, findings: &Findings) {
    let (before, after) = (&findings.before, &findings.after);
    let (was, now) = (own_data(&before.state), own_data(&after.state));
    let prefix = common_prefix(was, now);
    let suffix = common_suffix(was, now, prefix);
    let change = text_change(&readable_text(&before.state), &readable_text(&after.state));
    let _writing_to_a_string_cannot_fail = write!(
        text,
        "1. What assigning one control changed\n  Saved state changed: {} ({} bytes, then {})\n  The plugin's own data: {} bytes, then {}; the change spans bytes {} to {}: {} bytes became {}\n  Text that went: {}\n  Text that came: {}\n  Controls before: {}, after: {}\n",
        yes_or_no(before.state != after.state),
        before.state.len(),
        after.state.len(),
        was.len(),
        now.len(),
        prefix,
        was.len() - suffix,
        was.len() - suffix - prefix,
        now.len() - suffix - prefix,
        quoted_list(&change.went),
        quoted_list(&change.came),
        before.parameters.len(),
        after.parameters.len()
    );
    renamed_lines(text, &assigned(findings));
    let typed = findings.typed.trim();
    if !typed.is_empty() {
        let names_a_control = after.parameters.iter().any(|parameter| parameter.name.to_lowercase().contains(&typed.to_lowercase()));
        let _writing_to_a_string_cannot_fail = writeln!(
            text,
            "  The name you typed, \"{typed}\", is in the saved state: {}; names a control: {}",
            yes_or_no(names_the_sound(&readable_text(&after.state), typed)),
            yes_or_no(names_a_control)
        );
    }
}

fn swept_section(text: &mut String, findings: &Findings) {
    text.push_str("\n2. Setting the assigned control from SAW, announced\n");
    let _writing_to_a_string_cannot_fail = match (&findings.swept, assigned(findings).is_empty()) {
        (_, true) => writeln!(text, "  not tried: no control was renamed"),
        (None, false) => writeln!(text, "  not tried"),
        (Some(seen), false) => writeln!(text, "  The window followed: {}", if seen.is_empty() { "not said" } else { seen }),
    };
}

fn assigned(findings: &Findings) -> Vec<Renamed> {
    slots_renamed(&findings.before.parameters, &findings.after.parameters)
}

fn still_assigned(findings: &Findings, other: &Look) -> usize {
    let assigned = assigned(findings);
    let kept = slots_renamed(&findings.before.parameters, &other.parameters);
    assigned.iter().filter(|renamed| kept.contains(renamed)).count()
}

fn other_sound_section(text: &mut String, findings: &Findings) {
    text.push_str("\n3. After you picked another sound in the window\n");
    let _writing_to_a_string_cannot_fail = match &findings.other_sound {
        None => writeln!(text, "  not tried: no other sound was picked, or the saved state did not change"),
        Some(other) => writeln!(
            text,
            "  Saved state changed: {}\n  Still assigned: {} of {}",
            yes_or_no(other.state != findings.after.state),
            still_assigned(findings, other),
            assigned(findings).len()
        ),
    };
}

fn reloaded_section(text: &mut String, findings: &Findings) {
    text.push_str("\n4. A fresh copy loaded with the assigned state\n");
    match &findings.reloaded {
        Ok(reloaded) => {
            renamed_lines_as(text, "Already renamed as it loads, before it is given the state", &slots_renamed(&findings.before.parameters, &reloaded.as_loaded));
            renamed_lines_as(text, "Renamed once it is given the assigned state", &slots_renamed(&reloaded.as_loaded, &reloaded.with_state));
        }
        Err(refused) => {
            let _writing_to_a_string_cannot_fail = writeln!(text, "  refused: {refused}");
        }
    }
}

fn written_section(text: &mut String, findings: &Findings) {
    text.push_str("\n5. SAW writes the assignment into another state\n");
    match &findings.written {
        Ok(written) => {
            let _writing_to_a_string_cannot_fail = writeln!(
                text,
                "  Into: {}\n  Placed by {} bytes of context each side: {} bytes replaced by {}",
                written.into, written.context, written.went, written.came
            );
            renamed_lines(text, &written.renamed);
        }
        Err(not_written) => {
            let _writing_to_a_string_cannot_fail = writeln!(text, "  {not_written}");
        }
    }
}

pub fn report(findings: &Findings) -> String {
    let found = &findings.found;
    let mut text = format!("{} by {} ({}), {}\n\n", found.name, found.maker, found.id, kind_words(found.kind));
    changed_section(&mut text, findings);
    swept_section(&mut text, findings);
    other_sound_section(&mut text, findings);
    reloaded_section(&mut text, findings);
    written_section(&mut text, findings);
    text
}
