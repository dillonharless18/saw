use std::sync::Arc;

use rmcp::model::{JsonObject, Tool, ToolAnnotations};
use saw_core::tool_input::{PLUGIN_OPERATIONS, STRIP_ICONS, ViewChangeAsked, fields_of, fields_of_each, operations_of, set_notes_behind, set_view};
use saw_core::{AUDIO_WORD, LOUDEST_SEND, CHAT_WIDTHS, CLICK_LENGTHS_MS, CLICK_SEMITONES, CLICK_VOLUMES, HARD_SIDE, MASTER_AT_REST, MAX_BARS, MAX_GLIDE_MS, MAX_TRANSFORM_OPERATIONS, MAX_TEMPO, MIN_TEMPO, NOTE_NAMES, OFFERED_TIME_SIGNATURES, SCALES, SOUNDS, PaneWidths, SONG_MAP_HEIGHT_AS_BUILT, SONG_MAP_HEIGHTS, Session, TRACK_LIST_WIDTHS, ToolbarItem, sound_setting_ranges_in_words};
use serde_json::{Map, Value, json};

use crate::answers::{Asked, bars, overview, plugin_controls, proposals, seen_by};
use crate::editor::seen_in_words;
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
pub const SELECTION_AND_VIEW: &str = "selection_and_view";
pub const SET_VIEW: &str = "set_view";
pub const SET_NOTES_BEHIND: &str = "set_notes_behind";
pub const PLUGIN_CONTROLS: &str = "plugin_controls";

const PLUGIN_CONTROLS_SAYS: &str = "The controls of one plugin on a track, or of an effect on a bus or the master, that SAW may set, as the plugin names them, each \
with its range and unit, its named values or on or off, and where it is now, one per line: for example \"Cutoff: 20 to \
20000 Hz, now 1200\". Controls that share a name are numbered (\"Frequency 2\"). Slots whose names say nothing of what \
they do are counted, not listed: a plugin may name a control only once the user assigns it to a slot in its window. \
The overview says which plugins have controls and how many. place is 0 for the \
track's instrument plugin and n for its effect n, in the order the overview gives them; with track \"\", n is the master's \
effect n, which the whole mix goes through after every track and bus. words narrows the list to \
controls named with any of them (\"filter, cutoff\"), or \"\" lists them all.";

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
to_start_bar (from beat to_beat of it, if not 0), on one track (track) or on every track that takes notes (every_track \
true and no track). With on_top \
false the copies replace the notes that start in the bars they land on; with on_top true they are added on top of them. To vary a copy, write_notes the bars that should differ. \
variation and summary as for write_notes.";

const TRANSFORM_NOTES_SAYS: &str = "Propose a change to some notes without writing them out: target \"selection\" for \
the notes the user has selected in SAW (\"make these softer\"), or target \"bars\" for the notes on one track that start \
in bars start_bar to end_bar; and operations, one or more done in order as one change, each an operation with its value. transpose (semitones), quantise or snap_ends \
(step), swing (step 1/8 or 1/16 and percent 50 to 75: every start snaps to a swung grid whose second step of each pair \
sits at percent of the pair, 50 straight, about 67 triplets; hand nudges snap too; ends stay put where they can), set_velocity (velocity 1 to 127), scale_velocity (percent), change_velocity (velocity, negative for softer), \
move, set_length or change_length (step and count, negative for earlier or shorter), scale_length (percent), shift_pad on \
a drum kit (count). Velocity is for \"softer\", \"harder\" or \"play less hard\"; a plain \"quieter\" or \"louder\", \
\"turn it down\" or \"turn it up\", about a track means its fader, with mix_track, and about the whole song \
set_project's master_volume. While your proposal is open it changes the notes as you have proposed them. summary as for \
write_notes.";

const FINISH_PROPOSAL_SAYS: &str = "Say your open proposal is complete. It stays open for the user to accept or reject; \
your next write_notes, copy_bars or transform_notes starts a new proposal, which sets this one aside. Call it once the \
change the user asked for is all proposed.";

const BRING_BACK_SAYS: &str = "Bring back a set-aside proposal by its number from list_proposals. It opens again in \
place of any open proposal, which is set aside. Only the user accepts it. Your calls don't join it: your next \
write_notes, copy_bars or transform_notes starts a new proposal.";

const LAST_PROPOSAL_SAYS: &str = "What became of your last proposal, by its number: still open, accepted by the user, or \
set aside (rejected, replaced by a newer proposal, or by the user's own edit). Ask before building on it.";

const SELECTION_AND_VIEW_SAYS: &str = "What the user is looking at in SAW's editor, read from the window now: the notes \
they have selected, as note lines by track, or the clip they have selected; the track the editor shows; and the bars in \
view. Call it when the user speaks of \"these\", \"this\", \"the selected notes\" or what they are looking at. To change \
the selected notes, use transform_notes with target \"selection\".";

const SET_VIEW_SAYS: &str = "Change what the user is looking at in SAW's editor, as they do by hand: the track showing, \
the Grid step, the bars in view (show_start_bar and show_end_bar), and what is selected: the notes of a track in some bars \
(select \"bars\", from a beat of the first bar to a beat of the last with select_start_beat and select_end_beat, only select_pitches if given), one clip (select \"clip\" and a bar it plays in), named notes (select \
\"notes\" with select_notes, one per line as read_bars gives them), each added to the selection or taken out of it with select_how, or \"none\"; what R records on an instrument track \
(record_input), whether a hum snaps to the key (key_snap), whether the metronome clicks (metronome), whether R from stopped counts in a bar first (count_in), whether each pass recorded lands its notes' starts on the Grid step (record_snap), whether the song map shows above the piano roll, every track's clips across the whole song (clips_strip), whether each track picks its sound from a menu with an Open plugin button, rather than by a button with its plugin's name and a Change list (sound_menus), the metronome click's volume, pitch and length (click_volume, click_pitch, click_length), SAW's theme, System, Light or Dark (theme), and the icons on the strip at the window's right edge, in order (strip), which are kept for SAW as a whole; whether each track head in the track list shows its pan knob and its two notes-behind switches (pan_knobs, notes_behind_switches), which controls the toolbar leaves out (toolbar_hidden), how wide the track list and the chat are (track_list_width, chat_width) and how tall the song map may grow (song_map_height), kept with the project; and a layout, SAW's own Write or Mix or one the user saved, by its name (layout); a saved one sets the toolbar, the track heads, the song map, the sound menus, whether other tracks' notes show behind, the pane widths and the song map's height, all at once, before the other fields given, or with layout_action saves the layout in the window under a new name, updates a saved layout to it, or deletes one. Give only the ones to change. It changes nothing in the music \
and is not a proposal. Use it only when the user asks (\"show me the bass\", \"select the last two bars\"): showing another \
track lets go of what they had selected, and what is selected is what their next key acts on.";

const SET_NOTES_BEHIND_SAYS: &str = "Set whether other tracks' notes are drawn faintly behind the track the user is \
editing in SAW, as the switches in its track list do. all is the switch for every track at once (\"Show other tracks\"). \
For one track, name it in track and give on_others (whether its notes are drawn behind the other tracks), others_here \
(whether the other tracks' notes are drawn behind it), or both. Give only the ones to change. A track's own switches have \
no effect while all is off. Notes are only drawn behind a track of the same kind: a drum kit's hits are not drawn behind \
a track of pitches, nor pitches behind a kit. It changes nothing in the music and is not a proposal; it is saved with the \
project and is not an undo step. Use it only when the user asks (\"hide the other tracks\", \"show me the bass behind \
the chords\").";

const AT_ONCE: &str = "It is not a proposal: it takes effect at once, the user sees it in SAW and can undo it there, and \
an open proposal stays open unless this says otherwise. Change it only when the user asks for it.";

fn set_project_says() -> String {
    format!(
        "Change the project's settings: its time signature, length in bars, the bars the cycle plays (or beats of them), whether the \
         cycle is on, the tempo, the key and the master volume. Give only the ones to change; together they are one step for the user to undo. Time signature, \
         length, cycle, then tempo apply in that order, so length and cycle count bars of the new signature and length. Shortening the project \
         hides the notes past its new end without deleting them, and sets aside an open proposal that reaches past it; \
         lengthening brings them back and adds no clip. The key is a guide (its notes are marked in the editor) and \
         changes no notes. Audio does not follow the tempo: an audio clip stays on its bars and plays at its own \
         speed, so a slower tempo leaves silence after its audio and a faster one cuts its end off; a trimmed audio clip, or \
         the second part of a split one, still starts at the same moment of its audio, so the parts of a split no longer \
         meet exactly (a slower tempo repeats a little audio at the cut, a faster one skips a little); the answer says where \
         each audio clip's audio now runs out or how far it can be lengthened. The master volume turns the whole song down, never one track (that is mix_track's volume). Limits: \
         1 to {MAX_BARS} bars, {MIN_TEMPO} to {MAX_TEMPO} bpm, and 0 to {MASTER_AT_REST} for the master volume. {AT_ONCE}"
    )
}

fn change_track_says() -> String {
    format!(
        "Change the project's tracks, one change per call. add: a new, empty track playing sound, called name: the part's \
         role (\"Lead\", \"Bass\", \"Drums\"), not its sound's name, or empty for \"Track\" and its place; sound \"{AUDIO_WORD}\" makes an audio track, which holds no notes. duplicate: a copy of track \
         straight after it, with its notes and settings, called name (or \"<track> copy\"). rename: call track name. delete: \
         take track away with its notes, only when the user asked for that track to be deleted. move: put track in place \
         amount among the tracks, 1 at the top, as the overview lists them; the others close up around it. set_sound: have track play \
         sound; a track with notes cannot change to or from the drum kit. set_glide: how long a track playing one note at a \
         time slides into an overlapping note, amount milliseconds from 0 to {MAX_GLIDE_MS}. set_pan: place track between the \
         left and right speakers, amount from -{HARD_SIDE} (hard left) through 0 (the centre) to {HARD_SIDE} (hard right). \
         set_curve: change a track's volume or pan, a send's amount, or the master volume, over the song: points at moments \
         (bar.beat.tick, as the overview gives them), joined by ramps (a fade-in over bars 1 to 4 is 0 at 1 and the \
         fader's value at 5), straight unless a point's bend, -100 to 100, bows the ramp leaving it above (up) or below \
         (down) the straight line; two points at one moment are an instant jump; the points replace the curve's from the first moment \
         to the last and keep the rest, so one point adds it; while a setting has a curve its slider follows it and its own value \
         is not heard, so change the curve to change it; an empty points clears the curve. change_point: move one point of a \
         curve, points giving it as it is and then what it becomes, or delete it, giving it alone. \
         set_sound_settings: change the settings of the built-in sound a track plays, as sound_settings says, as one step; the \
         overview gives the settings that differ from the sound's own. set_plugin_controls: set controls of the plugin in place \
         amount on track (0 its instrument plugin, n its effect n), or of an effect on a bus (by its name in track) or on the \
         master with track \"\", as controls says, as one step the user can undo; \
         plugin_controls lists them with where each is now. add_bus: a new bus called name (or left out for \"Bus\" and a number), \
         a strip that tracks go to and that goes to Master, never into another bus; never called Master. rename_bus: call the bus track name. \
         delete_bus: take the bus track away; its tracks go to Master in the same step. route: send track to the bus name, \
         or to Master if name is left out. set_send: track (a track, or a bus by its name) sends amount, 0 to 100, of its sound after its \
         fader to the bus name, added last among its sends or, if it already sends there, changed; a send that would loop back is refused. \
         remove_send: track stops sending to the bus name. Reverb or delay for a track is a bus with that effect on it, sent to. \
         The overview says which bus a track goes to, what each track and bus sends, and lists the buses. \
         Adding or deleting a track sets an open proposal aside (the user can bring it back), and so does \
         changing a track it writes to into or out of the drum kit. {AT_ONCE}"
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
they sound, and the ones outside are hidden, not deleted. loop: repeat it up to the end of end_bar, stopping where the \
next clip on its track starts; its repeats play its own bars again, so write those bars to change every repeat. A clip \
moved, made, resized or copied onto repeats shortens that loop to end where it starts; a copy of a looped clip loops too, \
and duplicate with no to_bar lands after the repeats. A looped clip cannot be split: unloop it first. unloop: \
stop its repeats. For loop and unloop, bar may be any bar it or its repeats play in. fade_in, fade_out: an audio clip's fade \
over its start or to silence where its sound stops, lasting seconds (0 takes it off); the two cannot overlap. crossfade: \
into the audio clip starting where it ends, lasting seconds (0 takes it off), in place of the fades at that join. create: a new, empty clip on track over start_bar to end_bar, \
named name or after its track. A clip moved, duplicated, resized or created over others cuts them, and the result says \
how: never do that to make room unless the user asked. Every change but a rename or a fade sets an open proposal aside (the user \
can bring it back), so arrange the clips first and propose notes after.";

const MIX_TRACK_SAYS: &str = "Set how one track is heard: mute it, solo it, or set its volume, as the user does with the \
switches and fader on each track. Give only the ones to change. It takes effect at once and is saved with the project. \
Whether it is an undo step is a switch the user sets in SAW's Settings, and the result says which: when it is not, \
take it back by setting it back. A muted track is silent; while any track is soloed, only \
soloed tracks are heard. The volume only turns a track down: 100 is the top of the fader, where it plays as written, \
and 0 is silent. \"Quieter\" or \"louder\" about a track means its fader here, not the velocity of its notes. An open \
proposal stays open.";

fn schema(fields: Value) -> Arc<JsonObject> {
    Arc::new(fields.as_object().cloned().unwrap_or_default())
}

fn no_fields() -> Arc<JsonObject> {
    schema(json!({ "type": "object", "properties": {}, "additionalProperties": false }))
}

const READ_REGION: &str = "read_region";

fn operations_not_offered() -> Vec<(&'static str, &'static str)> {
    std::iter::once((CHANGE_CLIP, "import")).chain(PLUGIN_OPERATIONS.map(|operation| (CHANGE_TRACK, operation))).collect()
}

const FIELDS_NOT_OFFERED: [(&str, &str); 6] =
    [(WRITE_NOTES, "extend"), (COPY_BARS, "extend"), (TRANSFORM_NOTES, "extend"), (COPY_BARS, "source"), (COPY_BARS, "to_track"), (CHANGE_TRACK, "plugin")];

fn offered(tool: &str, listed: &'static [String], not_offered: &[(&str, &str)]) -> Vec<&'static str> {
    listed.iter().map(String::as_str).filter(|name| !not_offered.contains(&(tool, *name))).collect()
}

fn operations(tool: &str) -> Value {
    json!({ "type": "string", "enum": offered(tool, operations_of(tool), &operations_not_offered()) })
}

fn listed_fields(tool: &str, required: &[&str], form: impl Fn(&str) -> Option<Value>) -> Arc<JsonObject> {
    let properties: Map<String, Value> = offered(tool, fields_of(tool), &FIELDS_NOT_OFFERED)
        .into_iter()
        .map(|field| (field.to_string(), form(field).unwrap_or_else(|| panic!("saw-mcp has no form for {tool}'s field {field}"))))
        .collect();
    let mut fields = json!({ "type": "object", "properties": properties, "additionalProperties": false });
    if !required.is_empty() {
        fields["required"] = json!(required);
    }
    schema(fields)
}

fn bar_range() -> Arc<JsonObject> {
    listed_fields(READ_REGION, &["start_bar", "end_bar"], |field| match field {
        "start_bar" => Some(whole_from_one("The first bar to read, from 1.")),
        "end_bar" => Some(whole_from_one("The last bar to read, included.")),
        _ => None,
    })
}

fn plugin_place_fields() -> Arc<JsonObject> {
    listed_fields(PLUGIN_CONTROLS, &["track", "place"], |field| {
        Some(match field {
            "track" => text("The plugin's track, or a bus for its effects, named as the overview gives it, or \"\" for an effect on the master."),
            "place" => json!({ "type": "integer", "minimum": 0, "description": "0 for the track's instrument plugin, n for its effect n (the master's effect n, with track \"\")." }),
            "words" => text("Words to narrow the list to controls named with any of them, or \"\" (or left out) for every control."),
            _ => return None,
        })
    })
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
    listed_fields(WRITE_NOTES, &["track", "start_bar", "end_bar", "notes", "summary"], |field| {
        Some(match field {
            "track" => text("The track's name, as the overview gives it."),
            "start_bar" => whole_from_one("The first bar replaced, from 1."),
            "end_bar" => whole_from_one("The last bar replaced, included."),
            "notes" => text("Note lines, one per line, each starting in those bars; a sung note's line ends with its lyric in quotes."),
            "variation" => text(VARIATION),
            "summary" => text(SUMMARY),
            _ => return None,
        })
    })
}

fn copy_fields() -> Arc<JsonObject> {
    listed_fields(COPY_BARS, &["from_start_bar", "from_end_bar", "to_start_bar", "times", "on_top", "summary"], |field| {
        Some(match field {
            "track" => text("The track to copy on. Leave it out, or give \"\", with every_track true."),
            "every_track" => json!({ "type": "boolean", "description": "true to copy on every track that takes notes." }),
            "from_start_bar" => whole_from_one("The first bar copied."),
            "from_end_bar" => whole_from_one("The last bar copied, included."),
            "to_start_bar" => whole_from_one("Where the first copy starts."),
            "to_beat" => json!({
                "type": "integer",
                "minimum": 0,
                "description": "The beat of to_start_bar the first copy starts on, counted from 1 as the meter counts beats (in 6/8 \
                 an eighth note), or 0 (or left out) for the bar line. The copies still go back to back, each as long as the bars \
                 copied, so they can run over a bar line."
            }),
            "times" => json!({ "type": "integer", "minimum": 1, "maximum": 999, "description": "How many copies, one after another." }),
            "on_top" => json!({
                "type": "boolean",
                "description": "false: the copies replace the notes that start where they land. true: they are added on top of those \
                 notes, which stay (\"over\", \"layer\" or \"add\" means this), and with every_track a track with nothing to copy is \
                 left as it is."
            }),
            "variation" => text(VARIATION),
            "summary" => text(SUMMARY),
            _ => return None,
        })
    })
}

fn transform_fields() -> Arc<JsonObject> {
    listed_fields(TRANSFORM_NOTES, &["target", "operations", "summary"], |field| {
        Some(match field {
            "target" => json!({ "type": "string", "enum": ["selection", "bars"], "description": "\"selection\" for the notes the user has selected in SAW, or \"bars\" with track, start_bar and end_bar." }),
            "track" => text("With target \"bars\": the track whose notes change."),
            "start_bar" => whole_from_one("With target \"bars\": the first bar whose notes change."),
            "end_bar" => whole_from_one("With target \"bars\": the last bar whose notes change, included."),
            "pitches" => text(
                "With target \"bars\": only these pitches or pads change, separated by commas (\"closed-hat, open-hat\", \"G2\"); \
                 leave it out, or give \"\", for every note in those bars.",
            ),
            "operations" => json!({
                "type": "array",
                "minItems": 1,
                "maxItems": MAX_TRANSFORM_OPERATIONS,
                "description": "One or more operations, done in order to the same notes as one change (\"up a fifth and softer\" is transpose then scale_velocity).",
                "items": each_operation(),
            }),
            "summary" => text(SUMMARY),
            _ => return None,
        })
    })
}

fn each_operation() -> Value {
    let properties: Map<String, Value> = fields_of_each(TRANSFORM_NOTES, "operations")
        .iter()
        .map(|field| {
            let form = match field.as_str() {
                "operation" => operations(TRANSFORM_NOTES),
                "semitones" => json!({ "type": "integer", "description": "For transpose: not 0, at most 127 either way." }),
                "step" => json!({ "type": "string", "enum": ["1/4", "1/8", "1/16", "1/32"], "description": "For quantise, snap_ends, swing (1/8 or 1/16), move, set_length and change_length." }),
                "count" => json!({ "type": "integer", "description": "Steps for move, set_length and change_length; pads for shift_pad." }),
                "velocity" => json!({ "type": "integer", "description": "For set_velocity (1 to 127) and change_velocity (not 0)." }),
                "percent" => json!({ "type": "integer", "minimum": 1, "description": "For scale_velocity and scale_length; for swing, 50 to 75." }),
                _ => panic!("saw-mcp has no form for {TRANSFORM_NOTES}'s operation field {field}"),
            };
            (field.clone(), form)
        })
        .collect();
    json!({ "type": "object", "properties": properties, "required": ["operation"], "additionalProperties": false })
}

fn whole_up_to(most: u8, says: &str) -> Value {
    json!({ "type": "integer", "minimum": 0, "maximum": most, "description": says })
}

fn settings_fields() -> Arc<JsonObject> {
    let roots: Vec<&str> = NOTE_NAMES.iter().copied().chain(["none"]).collect();
    let scales: Vec<&str> = SCALES.iter().map(|scale| scale.id).collect();
    listed_fields(SET_PROJECT, &[], |field| {
        Some(match field {
            "time_signature" => json!({ "type": "string", "enum": *OFFERED_TIME_SIGNATURES, "description": "The song's one time signature. Nothing moves: notes, clips and the cycle sound where they did, the bars are counted afresh (bar numbers said before no longer match), and the length rounds up to whole bars." }),
            "length_bars" => whole_from_one("The project's new length in bars."),
            "cycle_start_bar" => whole_from_one("The cycle's first bar. Give both cycle bars or neither."),
            "cycle_end_bar" => whole_from_one("The cycle's last bar, included."),
            "cycle_start_beat" => whole_from_one("With the cycle bars: the beat of cycle_start_bar the cycle starts on, counted as the meter counts beats. Left out, it starts at the bar line."),
            "cycle_end_beat" => whole_from_one("With the cycle bars: the last beat of cycle_end_bar the cycle plays, included. Left out, it plays the whole bar."),
            "cycle" => json!({ "type": "boolean", "description": "true to turn the cycle on, false to turn it off, so that play runs from the playhead to the end of the project and stops. Giving the cycle's bars (with or without its beats) turns the cycle on as well, unless this is false." }),
            "tempo_bpm" => json!({ "type": "number", "description": "The new tempo in quarter notes a minute. Fractions are allowed." }),
            "key_root" => json!({ "type": "string", "enum": roots, "description": "The key's root, with sharps (A# for B flat), with key_scale; or \"none\" alone to take the project out of its key." }),
            "key_scale" => json!({ "type": "string", "enum": scales, "description": "The key's scale, with a key_root note." }),
            "master_volume" => whole_up_to(MASTER_AT_REST, &format!("The master fader, which turns the whole song down: {MASTER_AT_REST} plays as written, 0 is silent. Only when the user asks for the whole song to be quieter, never to fix one track.")),
            _ => return None,
        })
    })
}

fn track_fields() -> Arc<JsonObject> {
    let sounds: Vec<&str> = SOUNDS.iter().map(|sound| sound.id()).chain([AUDIO_WORD]).collect();
    listed_fields(CHANGE_TRACK, &["operation"], |field| {
        Some(match field {
            "operation" => operations(CHANGE_TRACK),
            "track" => text("The track changed, named as the overview gives it; for rename_bus and delete_bus, the bus; for set_send, remove_send and a send's curve, the track or bus sending; for set_plugin_controls, the plugin's track, a bus, or \"\" for an effect on the master. Not for add or add_bus."),
            "name" => text("For rename and rename_bus: the new name. For add, add_bus and duplicate: the new track's or bus's name, or left out for the usual one. For route: the bus, or left out for Master. For set_send, remove_send and a send's curve: the bus sent to."),
            "sound" => json!({ "type": "string", "enum": sounds, "description": "For add and set_sound: what the track plays." }),
            "amount" => json!({ "type": "integer", "minimum": -i64::from(HARD_SIDE), "description": format!("For set_glide: the glide time in milliseconds (0 is no slide). For set_pan: -{HARD_SIDE} (hard left) to {HARD_SIDE} (hard right), 0 at the centre. For set_send: 0 (nothing sent) to {LOUDEST_SEND}. For move: the track's new place, 1 at the top. For set_plugin_controls: the plugin's place, 0 the track's instrument plugin, n its effect n (or the master's effect n, with track \"\").") }),
            "setting" => json!({ "type": "string", "enum": ["volume", "pan", "master_volume", "send"], "description": "For set_curve and change_point: the setting the curve changes over the song; master_volume belongs to no track, so give track as \"\" with it; send is the send from track to the bus in name." }),
            "points" => json!({
                "type": "array",
                "description": format!("For set_curve: the curve's points, in the order they are heard, joined by ramps; at is a moment, bar.beat.tick such as \"3.2.000\" (\"3.2\" and \"3\" are read too), and two points at one moment are a jump. Values as the setting's own: volume, master_volume and send 0 to 100, pan -{HARD_SIDE} to {HARD_SIDE}. They replace the curve's points from the first moment given to the last, keeping the rest; an empty list clears the curve. bend, -100 to 100 and 0 or left out for straight, bows the ramp from the point to the next above (up) or below (down) the straight line. For change_point: the point as it is, then what it becomes, its bend included; alone, it is deleted."),
                "items": {
                    "type": "object",
                    "properties": { "at": { "type": "string" }, "value": { "type": "integer" }, "bend": { "type": "integer", "minimum": -100, "maximum": 100 } },
                    "required": ["at", "value"],
                    "additionalProperties": false
                }
            }),
            "sound_settings" => text(&sound_settings_say()),
            "controls" => text(CONTROLS_SAY),
            _ => return None,
        })
    })
}

const CONTROLS_SAY: &str = "For set_plugin_controls: each control's name exactly as plugin_controls lists it, then its value, \
separated by commas, such as \"Cutoff 1200, Shape Saw\": a number in the control's own unit and range, one of its named values, \
or on or off. Write numbers without commas (1200, not 1,200). A name plugin_controls does not list is refused.";

fn sound_settings_say() -> String {
    format!(
        "For set_sound_settings: settings and their values, separated by commas and applied in order, such as \"breath 0.3, vibrato 0.01\". \
         A value is a number, or \"default\" for the sound's own; \"default\" alone puts back every setting. {} A track playing a plugin, \
         an audio track and the drum kit have none.",
        sound_setting_ranges_in_words()
    )
}

fn clip_fields() -> Arc<JsonObject> {
    listed_fields(CHANGE_CLIP, &["operation", "track"], |field| {
        Some(match field {
            "operation" => operations(CHANGE_CLIP),
            "track" => text("The clip's track, named as the overview gives it."),
            "bar" => whole_from_one("Any bar the clip plays in; for split, the bar the second part starts at. Not for create."),
            "name" => text("For rename: the clip's new name. For create: its name, or left out to name it after its track."),
            "to_bar" => whole_from_one("For move and duplicate: where its first bar goes."),
            "to_track" => text("For move and duplicate: the track it goes onto, or left out for its own."),
            "start_bar" => whole_from_one("For create and resize: its first bar."),
            "end_bar" => whole_from_one("For create and resize: its last bar, included. For loop: the last bar its repeats reach."),
            "seconds" => json!({ "type": "number", "minimum": 0, "description": "For fade_in, fade_out and crossfade: how long it lasts, 0 to take it off. Leave it out otherwise." }),
            _ => return None,
        })
    })
}

fn mix_fields() -> Arc<JsonObject> {
    listed_fields(MIX_TRACK, &["track"], |field| {
        Some(match field {
            "track" => text("The track, named as the overview gives it."),
            "muted" => json!({ "type": "boolean", "description": "true to mute the track, false to unmute it." }),
            "soloed" => json!({ "type": "boolean", "description": "true to solo the track, false to end its solo." }),
            "volume" => json!({ "type": "integer", "minimum": 0, "maximum": 100, "description": "The fader: 100 plays as written, 0 is silent." }),
            _ => return None,
        })
    })
}

fn view_fields() -> Arc<JsonObject> {
    listed_fields(SET_VIEW, &[], |field| {
        Some(match field {
            "track" => text("The track to show, named as the overview gives it."),
            "grid" => json!({ "type": "string", "enum": ["1/4", "1/8", "1/16", "1/32"], "description": "The Grid step, as a note value. It is saved with the project and is not an undo step." }),
            "show_start_bar" => whole_from_one("The first bar to bring into view. Give both show bars or neither."),
            "show_end_bar" => whole_from_one("The last bar to bring into view, included."),
            "select" => json!({ "type": "string", "enum": ["none", "bars", "clip", "notes"], "description": "What to select, on the track showing (or the one named in track)." }),
            "select_start_bar" => whole_from_one("With select \"bars\": the first bar. With select \"clip\": a bar the clip plays in."),
            "select_end_bar" => whole_from_one("With select \"bars\": the last bar, included."),
            "select_notes" => text("With select \"notes\": the notes, one per line, each by its position and pitch (or pad), as read_bars gives them."),
            "select_pitches" => text("With select \"bars\": the pitches or pads to keep to, separated by commas (\"closed-hat, open-hat\", \"G2\")."),
            "select_start_beat" => whole_from_one("With select \"bars\": the beat of select_start_bar the selection starts on, counted as the meter counts beats. Left out, the whole of that bar."),
            "select_end_beat" => whole_from_one("With select \"bars\": the last beat of select_end_bar in the selection, included. Left out, the whole of that bar."),
            "select_how" => json!({ "type": "string", "enum": ["replace", "add", "remove"], "description": "With select \"bars\" or \"notes\": \"add\" adds those notes to what is selected (as Shift-box does), \"remove\" takes them out of it (as Shift-click does), only on the track showing; \"replace\", or left out, makes them the selection." }),
            "record_input" => json!({ "type": "string", "enum": ["keys", "voice"], "description": "What R records on an instrument track. Only when the user asks." }),
            "key_snap" => json!({ "type": "string", "enum": ["on", "off"], "description": "Whether a hum's notes snap to the project's key. Only when the user asks." }),
            "metronome" => json!({ "type": "boolean", "description": "true to turn the metronome on, so it clicks while the transport runs, playing or recording; false to turn it off. It is saved with the project and is not an undo step. Only when the user asks." }),
            "count_in" => json!({ "type": "boolean", "description": "true to have a recording started from stopped count in one bar first; false to have it start at once. It is saved with the project and is not an undo step. Only when the user asks." }),
            "record_snap" => json!({ "type": "boolean", "description": "true to have each pass the user records land its notes' starts on the editor's Grid step, keeping their lengths; false to keep their timing as played. It is saved with the project and is not an undo step. Only when the user asks." }),
            "clips_strip" => json!({ "type": "boolean", "description": "true to show the song map above the piano roll: one row per track with its clips across the whole song, the cycle and the playhead; false to hide it. It is saved with the project and is not an undo step. Only when the user asks." }),
            "sound_menus" => json!({ "type": "boolean", "description": "true to show each track's sound as a menu, with an Open plugin button under it for a plugin; false to show a button with the plugin's name that opens it, and a Change list under it. It is saved with the project and is not an undo step. Only when the user asks." }),
            "click_volume" => json!({ "type": "integer", "minimum": CLICK_VOLUMES.start(), "maximum": CLICK_VOLUMES.end(), "description": "How loud the metronome's click is, in percent: 100 is as built, 0 silent. Kept for SAW as a whole, not the project, and not an undo step; the count-in clicks with it too. Only when the user asks." }),
            "click_pitch" => json!({ "type": "integer", "minimum": CLICK_SEMITONES.start(), "maximum": CLICK_SEMITONES.end(), "description": "How high the metronome's click sounds, in semitones from its own pitch (0), -12 to 12; the accented click stays a fourth above the plain one. Kept for SAW as a whole. Only when the user asks." }),
            "click_length" => json!({ "type": "integer", "minimum": CLICK_LENGTHS_MS.start(), "maximum": CLICK_LENGTHS_MS.end(), "description": "How long the metronome's click rings, in milliseconds, 10 to 100 (30 as built). Kept for SAW as a whole. Only when the user asks." }),
            "pan_knobs" => json!({ "type": "boolean", "description": "true to show a small pan knob in each track head in the track list; false to hide it, leaving the pan as it is. Kept with the project, not an undo step. Only when the user asks." }),
            "notes_behind_switches" => json!({ "type": "boolean", "description": "true to show each track's two notes-behind switches on its head (its notes drawn on other tracks, other tracks' notes drawn here); false to hide them there, leaving them as they are and still in the track's right-click menu. Kept with the project. Only when the user asks." }),
            "theme" => json!({ "type": "string", "enum": ["system", "light", "dark"], "description": "SAW's colours: \"system\" follows macOS's light or dark appearance, \"light\" and \"dark\" hold SAW light or dark whatever macOS does. Kept for SAW as a whole, not the project, and not an undo step. Only when the user asks." }),
            "colours" => json!({ "type": "string", "description": "SAW's colour theme (Settings \u{25b8} Appearance): a theme's name, or a \"saw-theme:\" line you make then a short name for it. Kept for SAW as a whole, not the project, and not an undo step. A name SAW does not know is refused with every name and how to write a line. Only when the user asks (\"make it look like a sunset\")." }),
            "strip" => json!({ "type": "array", "items": { "type": "string", "enum": STRIP_ICONS }, "description": "The icons on the strip at the window's right edge, in order, each once: the rest come off it and still open by their keys; [] for none. Kept for SAW as a whole, not the project, and not an undo step. Only when the user asks (\"take Lens off the strip\")." }),
            "toolbar_hidden" => json!({ "type": "array", "items": { "type": "string", "enum": ToolbarItem::ALL.map(ToolbarItem::name) }, "description": "Every toolbar control to leave out of the toolbar, the whole list: [] shows them all. Play, Record and the status are always shown. A hidden control's key still works. Kept with the project, not an undo step. Only when the user asks (\"hide the tempo from the toolbar\")." }),
            "track_list_width" => json!({ "type": "integer", "minimum": TRACK_LIST_WIDTHS.start(), "maximum": TRACK_LIST_WIDTHS.end(), "description": format!("How wide the track list at the window's left is, in pixels, {} to {} ({} as built), as the user drags its edge. Part of the project's layout: kept with the project and in a layout saved, not an undo step. Only when the user asks (\"make the track list wider\").", TRACK_LIST_WIDTHS.start(), TRACK_LIST_WIDTHS.end(), PaneWidths::DEFAULT.track_list) }),
            "chat_width" => json!({ "type": "integer", "minimum": CHAT_WIDTHS.start(), "maximum": CHAT_WIDTHS.end(), "description": format!("How wide the chat at the window's right is, in pixels, {} to {} ({} as built), as the user drags its edge. Part of the project's layout: kept with the project and in a layout saved, not an undo step. Only when the user asks.", CHAT_WIDTHS.start(), CHAT_WIDTHS.end(), PaneWidths::DEFAULT.chat) }),
            "song_map_height" => json!({ "type": "integer", "minimum": SONG_MAP_HEIGHTS.start(), "maximum": SONG_MAP_HEIGHTS.end(), "description": format!("How tall the song map may grow, in pixels, {} to {} ({} as built), as the user drags its bottom edge; a song with fewer tracks keeps it as short as its rows. Part of the project's layout: kept with the project and in a layout saved, not an undo step. Only when the user asks (\"make the song map taller\").", SONG_MAP_HEIGHTS.start(), SONG_MAP_HEIGHTS.end(), SONG_MAP_HEIGHT_AS_BUILT) }),
            "layout" => json!({ "type": "string", "description": "\"Write\" or \"Mix\", SAW's own layouts, or the name of a layout the user saved in View \u{25b8} Layouts, to apply. \"Write\" shows the track list and piano roll, \"Mix\" the song map above the tracks as side-by-side channel strips; the two change nothing else, are kept for SAW as a whole and leave the project unedited. A saved layout sets which toolbar controls and track-head parts show, the song map, the sound menus, whether other tracks' notes show behind and the widths of the track list and the chat, the song map's height, and Write or Mix as it was saved; it is applied before the other fields of this call, and its parts mark the project edited and are not an undo step. A name that is neither SAW's own nor saved is refused with every name. Only when the user asks (\"switch to my mixing layout\")." }),
            "layout_action" => json!({ "type": "string", "enum": ["save", "update", "delete"], "description": "What to do with the layout named: leave it out to apply it; \"save\" saves the layout in the window under that new name, \"update\" makes that saved layout the one in the window, and \"delete\" deletes it from View \u{25b8} Layouts (projects keep the layout they have). Saved layouts are kept for SAW as a whole. Only when the user asks (\"save this as my mixing layout\")." }),
            _ => return None,
        })
    })
}

fn switch(says: &str) -> Value {
    json!({ "type": "string", "enum": ["on", "off", "unchanged"], "description": format!("{says} \"unchanged\", or left out, leaves it.") })
}

fn notes_behind_fields() -> Arc<JsonObject> {
    listed_fields(SET_NOTES_BEHIND, &[], |field| {
        Some(match field {
            "all" => switch("\"on\" to draw other tracks' notes behind the track showing at all, \"off\" for none."),
            "track" => text("The track on_others and others_here are for, named as the overview gives it. Only with one of them."),
            "on_others" => switch("Whether that track's notes are drawn behind the other tracks: \"on\" or \"off\"."),
            "others_here" => switch("Whether the other tracks' notes are drawn behind that track: \"on\" or \"off\"."),
            _ => return None,
        })
    })
}

fn view_asked(asked: &Asked) -> Result<ViewChangeAsked, String> {
    asked.read_by(set_view).map(ViewChangeAsked::View)
}

fn notes_behind_asked(asked: &Asked) -> Result<ViewChangeAsked, String> {
    asked.read_by(set_notes_behind).map(ViewChangeAsked::NotesBehind)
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
    Shows(fn(&Asked) -> Result<ViewChangeAsked, String>),
}

pub type SeesTheEditor = fn(&Value) -> bool;

pub struct SawTool {
    pub tool: Tool,
    pub answers: Answers,
    pub sees: SeesTheEditor,
}

fn never(_: &Value) -> bool {
    false
}

fn always(_: &Value) -> bool {
    true
}

fn when_the_selection_is_the_target(fields: &Value) -> bool {
    fields.get("target").and_then(Value::as_str) == Some("selection")
}

fn reads(tool: Tool, answer: fn(&Session, &Asked) -> Answered) -> SawTool {
    SawTool { tool: only_reads(tool), answers: Answers::Reads(answer), sees: never }
}

fn reads_the_editor(tool: Tool, answer: fn(&Session, &Asked) -> Answered) -> SawTool {
    SawTool { sees: always, ..reads(tool, answer) }
}

fn changes_the_view(tool: Tool, change: fn(&Asked) -> Result<ViewChangeAsked, String>) -> SawTool {
    SawTool { tool: tool.with_annotations(changes_deleting_nothing().idempotent(true)), answers: Answers::Shows(change), sees: never }
}

fn changes_deleting_nothing() -> ToolAnnotations {
    ToolAnnotations::new().read_only(false).destructive(false).idempotent(false).open_world(false)
}

fn changes(tool: Tool, answer: fn(&mut Session, &Asked) -> Answered) -> SawTool {
    SawTool { tool: tool.with_annotations(changes_deleting_nothing()), answers: Answers::Changes(answer), sees: never }
}

fn may_delete(tool: Tool, answer: fn(&mut Session, &Asked) -> Answered) -> SawTool {
    SawTool { tool: tool.with_annotations(changes_deleting_nothing().destructive(true)), answers: Answers::Changes(answer), sees: never }
}

pub fn saw_tools() -> Vec<SawTool> {
    vec![
        reads(Tool::new(PROJECT_OVERVIEW, OVERVIEW_SAYS, no_fields()), |session, asked| Ok(overview(session, asked.by))),
        reads(Tool::new(READ_BARS, READ_BARS_SAYS, bar_range()), |session, asked| bars(session.project(), session.audio_missing(), asked.fields)),
        reads(Tool::new(LIST_PROPOSALS, LIST_PROPOSALS_SAYS, no_fields()), |session, asked| Ok(proposals(session, asked.by, asked.at))),
        reads(Tool::new(PLUGIN_CONTROLS, PLUGIN_CONTROLS_SAYS, plugin_place_fields()), plugin_controls),
        changes(Tool::new(WRITE_NOTES, WRITE_NOTES_SAYS, write_fields()), proposing::write),
        changes(Tool::new(COPY_BARS, COPY_BARS_SAYS, copy_fields()), proposing::copy),
        SawTool { sees: when_the_selection_is_the_target, ..changes(Tool::new(TRANSFORM_NOTES, TRANSFORM_NOTES_SAYS, transform_fields()), proposing::transform) },
        changes(Tool::new(FINISH_PROPOSAL, FINISH_PROPOSAL_SAYS, no_fields()), proposing::finish),
        changes(Tool::new(BRING_BACK, BRING_BACK_SAYS, proposal_number()), proposing::bring_back),
        reads(Tool::new(LAST_PROPOSAL, LAST_PROPOSAL_SAYS, no_fields()), |session, asked| Ok(proposing::last_proposal_told(session, asked.by))),
        changes(Tool::new(SET_PROJECT, set_project_says(), settings_fields()), changing::settings),
        may_delete(Tool::new(CHANGE_TRACK, change_track_says(), track_fields()), changing::track),
        may_delete(Tool::new(CHANGE_CLIP, change_clip_says(), clip_fields()), changing::clip),
        changes(Tool::new(MIX_TRACK, MIX_TRACK_SAYS, mix_fields()), changing::mix),
        reads_the_editor(Tool::new(SELECTION_AND_VIEW, SELECTION_AND_VIEW_SAYS, no_fields()), |session, asked| {
            Ok(seen_in_words(session.project(), session.audio_missing(), seen_by(asked)?))
        }),
        changes_the_view(Tool::new(SET_VIEW, SET_VIEW_SAYS, view_fields()), view_asked),
        changes_the_view(Tool::new(SET_NOTES_BEHIND, SET_NOTES_BEHIND_SAYS, notes_behind_fields()), notes_behind_asked),
    ]
}

pub fn tools() -> Vec<Tool> {
    saw_tools().into_iter().map(|saw_tool| saw_tool.tool).collect()
}
