use std::sync::Arc;

use rmcp::model::{JsonObject, Tool, ToolAnnotations};
use saw_core::{AUDIO_WORD, MAX_BARS, MAX_GLIDE_MS, MAX_TEMPO, MIN_TEMPO, NOTE_NAMES, SCALES, SOUNDS, Session};
use serde_json::{Value, json};

use crate::answers::{Asked, bars, overview, proposals};
use crate::{changing, proposing};

pub const PROJECT_OVERVIEW: &str = "project_overview";
pub const READ_BARS: &str = "read_bars";
pub const LIST_PROPOSALS: &str = "list_proposals";
pub const WRITE_NOTES: &str = "write_notes";
pub const COPY_BARS: &str = "copy_bars";
pub const TRANSFORM_NOTES: &str = "transform_notes";
pub const FINISH_PROPOSAL: &str = "finish_proposal";
pub const BRING_BACK: &str = "bring_back";
pub const LAST_PROPOSAL: &str = "last_proposal";
pub const SET_PROJECT: &str = "set_project";
pub const CHANGE_TRACK: &str = "change_track";
pub const CHANGE_CLIP: &str = "change_clip";
pub const MIX_TRACK: &str = "mix_track";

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

const AT_ONCE: &str = "It is not a proposal: it takes effect at once, the user sees it in SAW and can undo it there, and \
an open proposal stays open unless this says otherwise. Change it only when the user asks for it.";

fn set_project_says() -> String {
    format!(
        "Change the project's settings: its length in bars, the bars the cycle plays (or beats of them), the tempo and \
         the key. Give only the ones to change; together they are one step for the user to undo. Length, then cycle, then \
         tempo apply in that order, so the cycle may name bars that only exist at the new length. Shortening the project \
         hides the notes past its new end without deleting them, and sets aside an open proposal that reaches past it; \
         lengthening brings them back and adds no clip. The key is a guide (its notes are marked in the editor) and \
         changes no notes. Limits: 1 to {MAX_BARS} bars, {MIN_TEMPO} to {MAX_TEMPO} bpm. {AT_ONCE}"
    )
}

fn change_track_says() -> String {
    format!(
        "Change the project's tracks, one change per call. add: a new, empty track playing sound, called name (or named \
         for its sound); sound \"{AUDIO_WORD}\" makes an audio track, which holds no notes. duplicate: a copy of track \
         straight after it, with its notes and settings, called name (or \"<track> copy\"). rename: call track name. delete: \
         take track away with its notes, only when the user asked for that track to be deleted. set_sound: have track play \
         sound; a track with notes cannot change to or from the drum kit. set_glide: how long a track playing one note at a \
         time slides into an overlapping note, amount milliseconds from 0 to {MAX_GLIDE_MS}. Adding or deleting a track \
         sets an open proposal aside (the user can bring it back), and so does changing a track it writes to into or out of \
         the drum kit. {AT_ONCE}"
    )
}

fn change_clip_says() -> String {
    format!("{CHANGE_CLIP_SAYS} {AT_ONCE}")
}

const CHANGE_CLIP_SAYS: &str = "Change the project's clips, one change per call. A clip is picked by its track and any \
bar it plays in (bar), never by its name. split: cut it into two at the start of bar (not its first bar); nothing heard \
changes. rename: give it name. delete: remove it with its notes, only when the user asked for that clip to be deleted. \
move: move it by whole bars so its first bar is to_bar, along its track or onto to_track; its notes go with it. \
duplicate: an independent copy whose first bar is to_bar (left out: straight after it, or the same bars on to_track). \
resize: make it start at start_bar and end at the end of end_bar (either left out keeps that edge); notes stay where \
they sound, and the ones outside are hidden, not deleted. create: a new, empty clip on track over start_bar to end_bar, \
named name or after its track. A clip moved, duplicated, resized or created over others cuts them, and the result says \
how: never do that to make room unless the user asked. Every change but a rename sets an open proposal aside (the user \
can bring it back), so arrange the clips first and propose notes after.";

const MIX_TRACK_SAYS: &str = "Set how one track is heard: mute it, solo it, or set its volume, as the user does with the \
switches and fader on each track. Give only the ones to change. It takes effect at once and is saved with the project, \
but it is not an undo step: to take it back, set it back. A muted track is silent; while any track is soloed, only \
soloed tracks are heard. The volume only turns a track down: 100 is the top of the fader, where it plays as written, \
and 0 is silent. \"Quieter\" or \"louder\" about a track means its fader here, not the velocity of its notes. An open \
proposal stays open.";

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

fn whole_from_zero(says: &str) -> Value {
    json!({ "type": "integer", "minimum": 0, "description": says })
}

fn settings_fields() -> Arc<JsonObject> {
    let roots: Vec<&str> = NOTE_NAMES.iter().copied().chain(["none"]).collect();
    let scales: Vec<&str> = SCALES.iter().map(|scale| scale.id).collect();
    schema(json!({
        "type": "object",
        "properties": {
            "length_bars": whole_from_one("The project's new length in bars."),
            "cycle_start_bar": whole_from_one("The cycle's first bar. Give both cycle bars or neither."),
            "cycle_end_bar": whole_from_one("The cycle's last bar, included."),
            "cycle_start_beat": whole_from_one("With the cycle bars: the beat of cycle_start_bar the cycle starts on, counted as the meter counts beats. Left out, it starts at the bar line."),
            "cycle_end_beat": whole_from_one("With the cycle bars: the last beat of cycle_end_bar the cycle plays, included. Left out, it plays the whole bar."),
            "tempo_bpm": { "type": "number", "description": "The new tempo in quarter notes a minute. Fractions are allowed." },
            "key_root": { "type": "string", "enum": roots, "description": "The key's root, with sharps (A# for B flat), with key_scale; or \"none\" alone to take the project out of its key." },
            "key_scale": { "type": "string", "enum": scales, "description": "The key's scale, with a key_root note." }
        },
        "additionalProperties": false
    }))
}

fn track_fields() -> Arc<JsonObject> {
    let sounds: Vec<&str> = SOUNDS.iter().map(|sound| sound.id()).chain([AUDIO_WORD]).collect();
    schema(json!({
        "type": "object",
        "properties": {
            "operation": { "type": "string", "enum": ["add", "duplicate", "rename", "delete", "set_sound", "set_glide"] },
            "track": text("The track changed, named as the overview gives it. Not for add."),
            "name": text("For rename: the new name. For add and duplicate: the new track's name, or left out for the usual one."),
            "sound": { "type": "string", "enum": sounds, "description": "For add and set_sound: what the track plays." },
            "amount": whole_from_zero("For set_glide: the glide time in milliseconds (0 is no slide).")
        },
        "required": ["operation"],
        "additionalProperties": false
    }))
}

fn clip_fields() -> Arc<JsonObject> {
    schema(json!({
        "type": "object",
        "properties": {
            "operation": { "type": "string", "enum": ["split", "rename", "delete", "move", "duplicate", "resize", "create"] },
            "track": text("The clip's track, named as the overview gives it."),
            "bar": whole_from_one("Any bar the clip plays in; for split, the bar the second part starts at. Not for create."),
            "name": text("For rename: the clip's new name. For create: its name, or left out to name it after its track."),
            "to_bar": whole_from_one("For move and duplicate: where its first bar goes."),
            "to_track": text("For move and duplicate: the track it goes onto, or left out for its own."),
            "start_bar": whole_from_one("For create and resize: its first bar."),
            "end_bar": whole_from_one("For create and resize: its last bar, included.")
        },
        "required": ["operation", "track"],
        "additionalProperties": false
    }))
}

fn mix_fields() -> Arc<JsonObject> {
    schema(json!({
        "type": "object",
        "properties": {
            "track": text("The track, named as the overview gives it."),
            "muted": { "type": "boolean", "description": "true to mute the track, false to unmute it." },
            "soloed": { "type": "boolean", "description": "true to solo the track, false to end its solo." },
            "volume": { "type": "integer", "minimum": 0, "maximum": 100, "description": "The fader: 100 plays as written, 0 is silent." }
        },
        "required": ["track"],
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
    Changes(fn(&mut Session, &Asked) -> Answered),
}

pub struct SawTool {
    pub tool: Tool,
    pub answers: Answers,
}

fn reads(tool: Tool, answer: fn(&Session, &Asked) -> Answered) -> SawTool {
    SawTool { tool: only_reads(tool), answers: Answers::Reads(answer) }
}

fn changing(tool: Tool, answer: fn(&mut Session, &Asked) -> Answered, can_delete: bool) -> SawTool {
    let annotations = ToolAnnotations::new().read_only(false).destructive(can_delete).idempotent(false).open_world(false);
    SawTool { tool: tool.with_annotations(annotations), answers: Answers::Changes(answer) }
}

fn proposes(tool: Tool, answer: fn(&mut Session, &Asked) -> Answered) -> SawTool {
    changing(tool, answer, false)
}

fn changes_at_once(tool: Tool, answer: fn(&mut Session, &Asked) -> Answered) -> SawTool {
    changing(tool, answer, false)
}

fn may_delete_at_once(tool: Tool, answer: fn(&mut Session, &Asked) -> Answered) -> SawTool {
    changing(tool, answer, true)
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
        changes_at_once(Tool::new(SET_PROJECT, set_project_says(), settings_fields()), changing::settings),
        may_delete_at_once(Tool::new(CHANGE_TRACK, change_track_says(), track_fields()), changing::track),
        may_delete_at_once(Tool::new(CHANGE_CLIP, change_clip_says(), clip_fields()), changing::clip),
        changes_at_once(Tool::new(MIX_TRACK, MIX_TRACK_SAYS, mix_fields()), changing::mix),
    ]
}

pub fn tools() -> Vec<Tool> {
    saw_tools().into_iter().map(|saw_tool| saw_tool.tool).collect()
}
