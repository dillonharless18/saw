use std::time::SystemTime;

use saw_core::tool_input::{BarsAsked, Fields, fields_read_for, read_region};
use saw_core::{ControlsChanged, ControlsToSet, MissingAudio, NO_PLUGINS_RUNNING, Project, Proposer, Session};
use serde_json::Value;

use crate::editor::{NO_EDITOR, NO_EDITOR_TO_SHOW, Seen};
use crate::proposing::{no_longer_open_told, said};
use crate::tools::{Answers, READ_BARS, SawTool, saw_tools, tools};

const AN_UNNAMED_APP: &str = "an unnamed app";
pub const MOST_CHARS_A_RESULT: usize = 40_000;
const ROOM_FOR_WHERE_TO_READ_ON: usize = 200;
const MOST_CHARS_OF_BARS: usize = MOST_CHARS_A_RESULT - ROOM_FOR_WHERE_TO_READ_ON;

pub type SetsControls<'a> = dyn Fn(&ControlsToSet) -> Result<ControlsChanged, String> + Sync + 'a;

pub fn no_plugins_running(_: &ControlsToSet) -> Result<ControlsChanged, String> {
    Err(NO_PLUGINS_RUNNING.to_string())
}

pub struct Asked<'a> {
    pub tool: &'a str,
    pub fields: &'a Value,
    pub by: &'a Proposer,
    pub at: SystemTime,
    pub seen: Option<&'a Seen>,
    pub recording: bool,
    pub sets_controls: &'a SetsControls<'a>,
}

fn blank(value: &Value) -> bool {
    value.as_str().is_some_and(|text| text.trim().is_empty())
}

fn blanks_left_out_where_a_field_can_be_left(tool: &str, sent: &Value) -> Value {
    let can_be_left = fields_read_for(tool, &Value::Object(Default::default()));
    match sent {
        Value::Object(given) => Value::Object(
            given.iter().filter(|(field, value)| !(blank(value) && can_be_left.get(field).is_some())).map(|(field, value)| (field.clone(), value.clone())).collect(),
        ),
        other => other.clone(),
    }
}

impl Asked<'_> {
    pub fn read_by<T>(&self, parse: fn(Fields, &str) -> Result<T, String>) -> Result<T, String> {
        let read = fields_read_for(self.tool, &blanks_left_out_where_a_field_can_be_left(self.tool, self.fields));
        parse(Fields::of(&read), &said(self.fields))
    }
}

pub fn seen_by<'a>(asked: &Asked<'a>) -> Result<&'a Seen, String> {
    asked.seen.ok_or_else(|| NO_EDITOR.to_string())
}

pub fn answering(tool: &str) -> Result<SawTool, String> {
    saw_tools().into_iter().find(|saw_tool| saw_tool.tool.name == tool).ok_or_else(|| no_such_tool(tool))
}

pub fn answer(session: &mut Session, asked: &Asked) -> Result<String, String> {
    match answering(asked.tool)?.answers {
        Answers::Reads(answer) => answer(session, asked),
        Answers::Changes(answer) => answer(session, asked),
        Answers::Shows(_) => Err(NO_EDITOR_TO_SHOW.to_string()),
    }
}

const MOST_CHARS_AN_APPS_NAME: usize = 60;

pub fn asking_app(announced: Option<String>) -> String {
    let name: String = announced.unwrap_or_default().chars().map(|c| if c.is_control() { ' ' } else { c }).take(MOST_CHARS_AN_APPS_NAME).collect();
    let name = name.trim();
    if name.is_empty() { AN_UNNAMED_APP.to_string() } else { name.to_string() }
}

fn no_such_tool(tool: &str) -> String {
    let names: Vec<String> = tools().into_iter().map(|tool| tool.name.to_string()).collect();
    format!("INVALID_INPUT: there is no tool \"{tool}\". The tools are {}.", names.join(", "))
}

pub fn overview(session: &Session, by: &Proposer) -> String {
    session.project().overview_with(session.audio_missing())
        + &session.plugin_controls_in_words()
        + &session.plugins_not_running_in_words()
        + &session.open_proposal_told_to(by).unwrap_or_default()
}

pub fn plugin_controls(session: &Session, asked: &Asked) -> Result<String, String> {
    let asked = asked.read_by(saw_core::tool_input::plugin_controls)?;
    session.plugin_controls(&asked).map_err(|refused| format!("INVALID_INPUT: {refused}"))
}

pub fn proposals(session: &Session, by: &Proposer, at: SystemTime) -> String {
    let open = session.open_proposal_told_to(by).unwrap_or_else(|| "No proposal is open.\n".to_string());
    format!("{}{open}{}\n", no_longer_open_told(session, by), session.set_aside_in_words(at))
}

pub fn bars(project: &Project, missing: &MissingAudio, fields: &Value) -> Result<String, String> {
    let said = serde_json::to_string(fields).unwrap_or_default();
    bars_asked(project, missing, read_region(Fields::of(fields), &said)?)
}

fn bars_asked(project: &Project, missing: &MissingAudio, BarsAsked { start_bar, end_bar }: BarsAsked) -> Result<String, String> {
    let read = |end_bar: u32| project.read_region_with(start_bar, end_bar, missing).map_err(|refused| format!("INVALID_INPUT: {refused}"));
    let all = read(end_bar)?;
    if all.len() <= MOST_CHARS_A_RESULT {
        return Ok(all);
    }
    let fits = |end_bar: u32| read(end_bar).is_ok_and(|text| text.len() <= MOST_CHARS_OF_BARS);
    if !fits(start_bar) {
        return Err(too_dense(start_bar));
    }
    let last = last_that_fits(start_bar, end_bar, fits);
    Ok(read(last)? + &where_to_read_on(last))
}

fn last_that_fits(fits_up_to: u32, too_far: u32, fits: impl Fn(u32) -> bool) -> u32 {
    let (mut fits_up_to, mut too_far) = (fits_up_to, too_far);
    while too_far - fits_up_to > 1 {
        let between = fits_up_to + (too_far - fits_up_to) / 2;
        if fits(between) { fits_up_to = between } else { too_far = between }
    }
    fits_up_to
}

fn where_to_read_on(last: u32) -> String {
    format!("This read stops after bar {last}, to fit in one result. Read on from bar {} with {READ_BARS}.\n", last + 1)
}

fn too_dense(bar: u32) -> String {
    format!(
        "INVALID_INPUT: bar {bar} alone holds more notes than one result can carry, so it cannot be read. Read the bars \
         around it, and tell the user that bar is too dense for you to read."
    )
}

#[cfg(test)]
mod tests;
