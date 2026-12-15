use std::fmt::Write;
use std::ops::RangeInclusive;

use super::TEST_BLOCK_FRAMES;
use super::probing::{Settle, put_back};
use crate::found::Found;
use crate::plugin::{Frame, NoteAt, NoteEvent, Parameter, Probed, Refused};
use crate::sounds::kind_words;

pub const CONTROLLERS_PROBED: RangeInclusive<u8> = 1..=119;
const VALUES_TRIED: [u8; 2] = [127, 0];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControllerTried {
    pub controller: u8,
    pub changed_at: Option<u8>,
    pub moved: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControllersProbe {
    pub changes_by_itself: bool,
    pub tried: Vec<ControllerTried>,
}

fn rendered_with(plugin: &mut dyn Probed, notes: &[NoteAt], settle: Settle) {
    let mut block = [Frame::SILENCE; TEST_BLOCK_FRAMES];
    plugin.render(notes, &mut block);
    settle(&*plugin);
}

fn sent(plugin: &mut dyn Probed, controller: u8, value: u8, settle: Settle) {
    rendered_with(plugin, &[NoteAt { frame: 0, event: NoteEvent::Control { controller, value } }], settle);
}

fn changes_by_itself(plugin: &mut dyn Probed, from: &[u8], settle: Settle) -> Result<bool, Refused> {
    put_back(plugin, from, settle)?;
    rendered_with(plugin, &[], settle);
    Ok(plugin.state()? != from)
}

fn moved_by(before: &[Parameter], after: &[Parameter]) -> Vec<String> {
    after
        .iter()
        .filter(|now| now.writable && before.iter().any(|was| was.id == now.id && was.value != now.value))
        .map(|now| now.name.clone())
        .collect()
}

fn tried(plugin: &mut dyn Probed, from: &[u8], controller: u8, settle: Settle) -> Result<ControllerTried, Refused> {
    put_back(plugin, from, settle)?;
    let before = plugin.parameters();
    for value in VALUES_TRIED {
        sent(plugin, controller, value, settle);
        if plugin.state()? != from {
            return Ok(ControllerTried { controller, changed_at: Some(value), moved: moved_by(&before, &plugin.parameters()) });
        }
    }
    Ok(ControllerTried { controller, changed_at: None, moved: Vec::new() })
}

pub fn probe_controllers(plugin: &mut dyn Probed, from: &[u8], controllers: RangeInclusive<u8>, settle: Settle) -> Result<ControllersProbe, Refused> {
    let changes_by_itself = changes_by_itself(plugin, from, settle)?;
    let tried: Result<Vec<_>, _> = controllers.map(|controller| tried(plugin, from, controller, settle)).collect();
    put_back(plugin, from, settle)?;
    Ok(ControllersProbe { changes_by_itself, tried: tried? })
}

fn changed_line(tried: &ControllerTried, value: u8) -> String {
    let moved = if tried.moved.is_empty() { "no settable control".to_string() } else { tried.moved.join(", ") };
    format!("  CC {} at {value}: moved {moved}\n", tried.controller)
}

pub fn controllers_report(found: &Found, probe: &ControllersProbe) -> String {
    let tried = &probe.tried;
    let mut text = format!("{} by {} ({}), {}\n", found.name, found.maker, found.id, kind_words(found.kind));
    let (first, last) = (CONTROLLERS_PROBED.start(), CONTROLLERS_PROBED.end());
    let values = VALUES_TRIED.map(|value| value.to_string()).join(", then ");
    let _writing_to_a_string_cannot_fail = writeln!(text, "Sent CC {first} to {last} one at a time, each from the state it loaded with, at {values} if the first changed nothing.\n");
    if probe.changes_by_itself {
        text.push_str("Its saved state changes from playing a block with no controller at all, so a change below may not be the controller's doing.\n\n");
    }
    let changed: Vec<String> = tried.iter().filter_map(|tried| tried.changed_at.map(|value| changed_line(tried, value))).collect();
    let _writing_to_a_string_cannot_fail = writeln!(text, "Controllers that changed its saved state: {} of {}", changed.len(), tried.len());
    text.push_str(&if changed.is_empty() { "  none\n".to_string() } else { changed.concat() });
    let _writing_to_a_string_cannot_fail = writeln!(text, "Controllers that changed nothing: {}", tried.len() - changed.len());
    text
}
