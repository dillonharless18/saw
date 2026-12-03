use std::sync::Arc;

use rmcp::model::{JsonObject, Tool, ToolAnnotations};
use saw_core::Session;
use serde_json::{Value, json};

use crate::answers::{Asked, bars, overview, proposals};
use crate::proposing;

pub const PROJECT_OVERVIEW: &str = "project_overview";
pub const READ_BARS: &str = "read_bars";
pub const LIST_PROPOSALS: &str = "list_proposals";
pub const WRITE_NOTES: &str = "write_notes";
pub const COPY_BARS: &str = "copy_bars";
pub const TRANSFORM_NOTES: &str = "transform_notes";
pub const FINISH_PROPOSAL: &str = "finish_proposal";
pub const BRING_BACK: &str = "bring_back";
pub const LAST_PROPOSAL: &str = "last_proposal";

const OVERVIEW_SAYS: &str = "What is in the project open in SAW: its tempo, time signature, cycle, length and key, where \
notes sound, each track in order with what it plays, its clips and how many notes start in each of its bars, and any \
proposal still open. Call it first, and again when the user may have changed something.";

const READ_BARS_SAYS: &str = "The music of a range of bars, start_bar to end_bar, both included and counted from 1: the \
clips that reach into them and every note that starts in them, by track, as note lines. A result holds at most what one \
reply can carry: when the bars do not fit, it reads as many whole bars as fit from start_bar and its last line names the \
bar to read on from.";

const LIST_PROPOSALS_SAYS: &str = "The proposal open in SAW, whoever made it, and the proposals set aside, newest first, \
each with its number, who made it, its tracks and bars, what its card shows, why it was set aside and whether it can be \
brought back. Only the user accepts or rejects a proposal.";

const WRITE_NOTES_SAYS: &str = "Propose notes for bars start_bar to end_bar on one track: they replace every note that \
starts in those bars on that track (notes \"\" clears them). notes are note lines, one per line, each starting in those \
bars. variation is a short label that offers this as one of several alternatives the user picks between (the writes \
with one label build that alternative), or \"\" for none: a proposal's writes are all labelled or none are. summary is \
one or two sentences in plain words on what this changes in the music, never a count of notes.";

const COPY_BARS_SAYS: &str = "Propose a copy of bars from_start_bar to from_end_bar, laid times times in a row from \
to_start_bar, on one track (track) or on every track that takes notes (every_track true and no track). The copies \
replace the notes that start in the bars they land on. To vary a copy, write_notes the bars that should differ. \
variation and summary as for write_notes.";

const TRANSFORM_NOTES_SAYS: &str = "Propose a change to the notes on one track that start in bars start_bar to end_bar, \
without writing them out: target \"bars\" and an operation with its value. transpose (semitones), quantise or snap_ends \
(step), set_velocity (velocity 1 to 127), scale_velocity (percent), change_velocity (velocity, negative for softer), \
move, set_length or change_length (step and count, negative for earlier or shorter), scale_length (percent), shift_pad on \
a drum kit (count). While your proposal is open it changes the notes as you have proposed them. summary as for \
write_notes.";

const FINISH_PROPOSAL_SAYS: &str = "Say your open proposal is complete. It stays open for the user to accept or reject; \
your next write_notes, copy_bars or transform_notes starts a new proposal, which sets this one aside. Call it once the \
change the user asked for is all proposed.";

const BRING_BACK_SAYS: &str = "Bring back a set-aside proposal by its number from list_proposals. It opens again in \
place of any open proposal, which is set aside. Only the user accepts it. Your calls don't join it: your next \
write_notes, copy_bars or transform_notes starts a new proposal.";

const LAST_PROPOSAL_SAYS: &str = "What became of your last proposal, by its number: still open, accepted by the user, or \
set aside (rejected, replaced by a newer proposal, or by the user's own edit). Ask before building on it.";

fn schema(fields: Value) -> Arc<JsonObject> {
    Arc::new(fields.as_object().cloned().unwrap_or_default())
}

fn no_fields() -> Arc<JsonObject> {
    schema(json!({ "type": "object", "properties": {}, "additionalProperties": false }))
}

fn bar_range() -> Arc<JsonObject> {
    let bar = |says: &str| json!({ "type": "integer", "minimum": 1, "description": says });
    schema(json!({
        "type": "object",
        "properties": { "start_bar": bar("The first bar to read, from 1."), "end_bar": bar("The last bar to read, included.") },
        "required": ["start_bar", "end_bar"],
        "additionalProperties": false
    }))
}

fn whole_from_one(says: &str) -> Value {
    json!({ "type": "integer", "minimum": 1, "description": says })
}

fn text(says: &str) -> Value {
    json!({ "type": "string", "description": says })
}

const SUMMARY: &str = "What this changes in the music, in plain words.";
const VARIATION: &str = "A short label for one of several alternatives, or \"\" for none.";

fn write_fields() -> Arc<JsonObject> {
    schema(json!({
        "type": "object",
        "properties": {
            "track": text("The track's name, as the overview gives it."),
            "start_bar": whole_from_one("The first bar replaced, from 1."),
            "end_bar": whole_from_one("The last bar replaced, included."),
            "notes": text("Note lines, one per line, each starting in those bars."),
            "variation": text(VARIATION),
            "summary": text(SUMMARY)
        },
        "required": ["track", "start_bar", "end_bar", "notes", "summary"],
        "additionalProperties": false
    }))
}

fn copy_fields() -> Arc<JsonObject> {
    schema(json!({
        "type": "object",
        "properties": {
            "track": text("The track to copy on. Leave it out, or give \"\", with every_track true."),
            "every_track": { "type": "boolean", "description": "true to copy on every track that takes notes." },
            "from_start_bar": whole_from_one("The first bar copied."),
            "from_end_bar": whole_from_one("The last bar copied, included."),
            "to_start_bar": whole_from_one("Where the first copy starts."),
            "times": { "type": "integer", "minimum": 1, "maximum": 999, "description": "How many copies, one after another." },
            "variation": text(VARIATION),
            "summary": text(SUMMARY)
        },
        "required": ["from_start_bar", "from_end_bar", "to_start_bar", "times", "summary"],
        "additionalProperties": false
    }))
}

fn transform_fields() -> Arc<JsonObject> {
    let operations = ["transpose", "quantise", "snap_ends", "set_velocity", "scale_velocity", "change_velocity", "move", "set_length", "change_length", "scale_length", "shift_pad"];
    schema(json!({
        "type": "object",
        "properties": {
            "target": { "type": "string", "enum": ["bars"] },
            "track": text("The track whose notes change."),
            "start_bar": whole_from_one("The first bar whose notes change."),
            "end_bar": whole_from_one("The last bar whose notes change, included."),
            "operation": { "type": "string", "enum": operations },
            "semitones": { "type": "integer", "description": "For transpose: not 0, at most 127 either way." },
            "step": { "type": "string", "enum": ["1/4", "1/8", "1/16", "1/32"], "description": "For quantise, snap_ends, move, set_length and change_length." },
            "count": { "type": "integer", "description": "Steps for move, set_length and change_length; pads for shift_pad." },
            "velocity": { "type": "integer", "description": "For set_velocity (1 to 127) and change_velocity (not 0)." },
            "percent": { "type": "integer", "minimum": 1, "description": "For scale_velocity and scale_length." },
            "summary": text(SUMMARY)
        },
        "required": ["target", "track", "start_bar", "end_bar", "operation", "summary"],
        "additionalProperties": false
    }))
}

fn proposal_number() -> Arc<JsonObject> {
    schema(json!({
        "type": "object",
        "properties": { "id": whole_from_one("The set-aside proposal's number, from list_proposals.") },
        "required": ["id"],
        "additionalProperties": false
    }))
}

fn only_reads(tool: Tool) -> Tool {
    tool.with_annotations(ToolAnnotations::new().read_only(true).destructive(false).idempotent(true).open_world(false))
}

pub type Answered = Result<String, String>;

#[derive(Clone, Copy)]
pub enum Answers {
    Reads(fn(&Session, &Asked) -> Answered),
    Proposes(fn(&mut Session, &Asked) -> Answered),
}

pub struct SawTool {
    pub tool: Tool,
    pub answers: Answers,
}

fn reads(tool: Tool, answer: fn(&Session, &Asked) -> Answered) -> SawTool {
    SawTool { tool: only_reads(tool), answers: Answers::Reads(answer) }
}

fn proposes(tool: Tool, answer: fn(&mut Session, &Asked) -> Answered) -> SawTool {
    let changes_only_whats_proposed = ToolAnnotations::new().read_only(false).destructive(false).idempotent(false).open_world(false);
    SawTool { tool: tool.with_annotations(changes_only_whats_proposed), answers: Answers::Proposes(answer) }
}

pub fn saw_tools() -> Vec<SawTool> {
    vec![
        reads(Tool::new(PROJECT_OVERVIEW, OVERVIEW_SAYS, no_fields()), |session, asked| Ok(overview(session, asked.by))),
        reads(Tool::new(READ_BARS, READ_BARS_SAYS, bar_range()), |session, asked| bars(session.project(), asked.fields)),
        reads(Tool::new(LIST_PROPOSALS, LIST_PROPOSALS_SAYS, no_fields()), |session, asked| Ok(proposals(session, asked.by, asked.at))),
        proposes(Tool::new(WRITE_NOTES, WRITE_NOTES_SAYS, write_fields()), proposing::write),
        proposes(Tool::new(COPY_BARS, COPY_BARS_SAYS, copy_fields()), proposing::copy),
        proposes(Tool::new(TRANSFORM_NOTES, TRANSFORM_NOTES_SAYS, transform_fields()), proposing::transform),
        proposes(Tool::new(FINISH_PROPOSAL, FINISH_PROPOSAL_SAYS, no_fields()), proposing::finish),
        proposes(Tool::new(BRING_BACK, BRING_BACK_SAYS, proposal_number()), proposing::bring_back),
        reads(Tool::new(LAST_PROPOSAL, LAST_PROPOSAL_SAYS, no_fields()), |session, asked| Ok(proposing::last_proposal_told(session, asked.by))),
    ]
}

pub fn tools() -> Vec<Tool> {
    saw_tools().into_iter().map(|saw_tool| saw_tool.tool).collect()
}
