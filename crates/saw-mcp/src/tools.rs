use std::sync::Arc;

use rmcp::model::{JsonObject, Tool, ToolAnnotations};
use serde_json::{Value, json};

pub const PROJECT_OVERVIEW: &str = "project_overview";
pub const READ_BARS: &str = "read_bars";
pub const LIST_PROPOSALS: &str = "list_proposals";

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

fn schema(fields: Value) -> Arc<JsonObject> {
    match fields {
        Value::Object(schema) => Arc::new(schema),
        _ => unreachable!("a tool's schema is a JSON object"),
    }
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

fn only_reads(tool: Tool) -> Tool {
    tool.with_annotations(ToolAnnotations::new().read_only(true).destructive(false).idempotent(true).open_world(false))
}

pub fn tools() -> Vec<Tool> {
    [
        Tool::new(PROJECT_OVERVIEW, OVERVIEW_SAYS, no_fields()),
        Tool::new(READ_BARS, READ_BARS_SAYS, bar_range()),
        Tool::new(LIST_PROPOSALS, LIST_PROPOSALS_SAYS, no_fields()),
    ]
    .into_iter()
    .map(only_reads)
    .collect()
}
