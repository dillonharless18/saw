import type { ToolOutcome } from "../model/chat";
import type { ToolCall } from "../model/provider";
import type { ChatToolName } from "../model/tools";
import { BLEND_ID, blendNamed, blendOf, lensNamed, lensOf, NO_LENS, NO_LENS_WORD, partPicked } from "../model/lenses";
import { everyListedOperation, isOneOf } from "../model/toolRequests";
import { tracksSaid } from "../model/galant/run";
import { schemaOf } from "../model/galant/schemata";
import { DRUM_PATTERNS, PATTERN_IDS } from "../model/drumPatterns/patterns";
import { CURVE_SETTINGS, type CurveSetting } from "../bridge";

type ToolInput = Record<string, unknown>;

interface Verb {
  doing: string;
  done: string;
  bare: string;
}

interface Step {
  verb: Verb;
  what: string;
}

type Describe = (input: ToolInput) => Step;

const partsNamed = (parts: unknown): string => {
  const ids = (Array.isArray(parts) ? parts : []).map(String);
  const blended = blendNamed(blendOf(ids.flatMap((id) => partPicked(id) ?? [])).picked);
  return [blended, ...ids.filter((id) => partPicked(id) === undefined)].filter((each) => each !== "").join(", ");
};

const verb = (doing: string, done: string, bare: string): Verb => ({ doing, done, bare });

const READING = verb("Reading", "Read", "read");
const WRITING = verb("Writing", "Wrote", "write");
const CHANGING = verb("Changing", "Changed", "change");
const COPYING = verb("Copying", "Copied", "copy");
const ADDING = verb("Adding", "Added", "add");
const DUPLICATING = verb("Duplicating", "Duplicated", "duplicate");
const RENAMING = verb("Renaming", "Renamed", "rename");
const DELETING = verb("Deleting", "Deleted", "delete");
const SETTING = verb("Setting", "Set", "set");
const SAVING = verb("Saving", "Saved", "save");
const PANNING = verb("Panning", "Panned", "pan");
const SENDING = verb("Sending", "Sent", "send");
const SPLITTING = verb("Splitting", "Split", "split");
const MOVING = verb("Moving", "Moved", "move");
const RESIZING = verb("Resizing", "Resized", "resize");
const MAKING = verb("Making", "Made", "make");
const PICKING = verb("Picking", "Picked", "pick");
const PUTTING = verb("Putting", "Put", "put");
const BRINGING_BACK = verb("Bringing back", "Brought back", "bring back");
const LOOKING = verb("Looking", "Looked", "look");
const USING = verb("Using", "Used", "use");
const SHOWING = verb("Showing", "Showed", "show");
const REMOVING = verb("Removing", "Removed", "remove");
const CHECKING = verb("Checking", "Checked", "check");
const VOICING = verb("Voicing", "Voiced", "voice");
const FINDING = verb("Finding", "Found", "find");
const REWRITING = verb("Rewriting", "Rewrote", "rewrite");
const SWITCHING_OFF = verb("Switching off", "Switched off", "switch off");
const SWITCHING_ON = verb("Switching on", "Switched on", "switch on");
const ASKING = verb("Asking", "Asked", "ask");
const UPDATING = verb("Updating", "Updated", "update");
const RESTARTING = verb("Restarting", "Restarted", "restart");
const LOOPING = verb("Looping", "Looped", "loop");
const STOPPING = verb("Stopping", "Stopped", "stop");

const step = (verb: Verb, what: string): Step => ({ verb, what });

const lensOrSavedNamed = (lens: string): string => (lensOf(lens) === NO_LENS ? `your saved lens "${lens}"` : lensNamed(lens));

const pluginPlace = (place: unknown) => (place === 0 ? "the instrument" : `effect ${place}`);

const bars = (start: unknown, end: unknown) => (start === end ? `bar ${start}` : `bars ${start} to ${end}`);

const barRange = (input: ToolInput) => bars(input.start_bar, input.end_bar);

const timesOver = (input: ToolInput) => (input.times === 1 ? "" : `, ${input.times} times`);

const inVariation = (input: ToolInput) => (typeof input.variation === "string" && input.variation !== "" ? ` (${input.variation})` : "");

const patternNamed = (id: unknown) => (isOneOf(PATTERN_IDS, id) ? `the ${DRUM_PATTERNS[id].name} pattern` : "a drum pattern");
const schemaNamed = (id: unknown) => (typeof id === "string" ? schemaOf(id)?.name : undefined) ?? "schema";

const withArticle = (word: string) => `${/^[aeiou]/i.test(word) ? "an" : "a"} ${word}`;

function copiedFrom(input: ToolInput): string {
  const copied = bars(input.from_start_bar, input.from_end_bar);
  return input.every_track !== true ? `${copied} of ${input.track}${input.to_track ? ` to ${input.to_track} at` : " to"}` : `${copied} to`;
}

function selectionCopied(input: ToolInput): string {
  const where = input.to_start_bar === 0 ? "straight after them" : `at bar ${input.to_start_bar}`;
  return `the selected notes${input.to_track ? ` to ${input.to_track}` : ""} ${where}${timesOver(input)}`;
}

const copied = (input: ToolInput) =>
  input.source === "selection" ? selectionCopied(input) : `${copiedFrom(input)} bar ${input.to_start_bar}${timesOver(input)}`;

const THE_TRACKS = step(CHANGING, "the tracks");

const MASTER = "Master";

const tracksNamed = (tracks: unknown) => (Array.isArray(tracks) ? tracks.join(" and ") : "the tracks");

const effectsOwner = (named: unknown) => (typeof named === "string" && named.trim() !== "" ? named : MASTER);

const CURVES: Readonly<Record<CurveSetting, (input: ToolInput) => string>> = {
  volume: (input) => `the volume curve of ${input.track}`,
  pan: (input) => `the pan curve of ${input.track}`,
  send: (input) => `the curve of the send from ${input.track} to the bus ${input.name}`,
  master_volume: () => `the ${MASTER} volume curve`,
  control: (input) => `the ${input.name} curve of effect ${input.amount} on ${effectsOwner(input.track)}`,
};

const curveOf = (input: ToolInput) =>
  isOneOf(CURVE_SETTINGS, input.setting) ? CURVES[input.setting](input) : `the curve of ${input.track}`;

const pointCount = (points: unknown) => (Array.isArray(points) ? points.length : 0);

const TRACK_CHANGES = everyListedOperation<Record<string, Describe>>("the chat's words for", "change_track", {
  add: (input) => step(ADDING, input.name ? `a track called ${input.name}` : `${withArticle(String(input.sound))} track`),
  duplicate: (input) => step(DUPLICATING, `${input.track}`),
  rename: (input) => step(RENAMING, `${input.track} to ${input.name}`),
  delete: (input) => step(DELETING, `${input.track}`),
  move: (input) => step(MOVING, `${input.track} to place ${input.amount}`),
  set_sound: (input) => step(CHANGING, `the sound of ${input.track} to ${input.sound}`),
  set_glide: (input) => step(SETTING, `the glide on ${input.track}`),
  set_pan: (input) => step(PANNING, `${input.track}`),
  set_curve: (input) => (pointCount(input.points) === 0 ? step(REMOVING, curveOf(input)) : step(WRITING, `points on ${curveOf(input)}`)),
  change_point: (input) => step(pointCount(input.points) === 1 ? DELETING : CHANGING, `a point on ${curveOf(input)}`),
  set_plugin: (input) => step(CHANGING, `the sound of ${input.track} to a plugin`),
  clear_plugin: (input) => step(CHANGING, `the sound of ${input.track} back to its built-in sound`),
  add_effect: (input) => step(ADDING, `an effect to ${effectsOwner(input.track)}`),
  remove_effect: (input) => step(REMOVING, `effect ${input.amount} from ${effectsOwner(input.track)}`),
  move_effect: (input) => step(MOVING, `effect ${input.amount} from ${effectsOwner(input.track)} to ${effectsOwner(input.name)}`),
  effect_off: (input) => step(SWITCHING_OFF, `effect ${input.amount} on ${effectsOwner(input.track)}`),
  effect_on: (input) => step(SWITCHING_ON, `effect ${input.amount} on ${effectsOwner(input.track)}`),
  set_sound_settings: (input) => step(CHANGING, `the sound settings of ${input.track}`),
  set_plugin_controls: (input) => step(SETTING, `the controls of ${pluginPlace(input.amount)} on ${input.track}`),
  add_bus: (input) => step(MAKING, input.name ? `a bus called ${input.name}` : "a bus"),
  rename_bus: (input) => step(RENAMING, `the bus ${input.track} to ${input.name}`),
  delete_bus: (input) => step(DELETING, `the bus ${input.track}`),
  route: (input) => step(SENDING, `${input.track} to ${input.name ? `the bus ${input.name}` : MASTER}`),
  set_send: (input) => step(SENDING, `${input.amount}% of ${input.track} to the bus ${input.name}`),
  remove_send: (input) => step(REMOVING, `the send from ${input.track} to the bus ${input.name}`),
});

const theClip = (input: ToolInput) => `the ${input.track} clip in bar ${input.bar}`;

const onTrack = (input: ToolInput) => (input.to_track ? ` on ${input.to_track}` : "");

function resizedTo(input: ToolInput): string {
  if (!input.end_bar) return `start at bar ${input.start_bar}`;
  if (!input.start_bar) return `end at bar ${input.end_bar}`;
  return barRange(input);
}

const THE_CLIPS = step(CHANGING, "the clips");

const CLIP_CHANGES = everyListedOperation<Record<string, Describe>>("the chat's words for", "change_clip", {
  split: (input) => step(SPLITTING, `the ${input.track} clip at bar ${input.bar}`),
  rename: (input) => step(RENAMING, `${theClip(input)} to ${input.name}`),
  delete: (input) => step(DELETING, theClip(input)),
  move: (input) => step(MOVING, `${theClip(input)} to bar ${input.to_bar}${onTrack(input)}`),
  duplicate: (input) => step(COPYING, `${theClip(input)} to ${input.to_bar ? `bar ${input.to_bar}` : "just after it"}`),
  resize: (input) => step(RESIZING, `${theClip(input)} to ${resizedTo(input)}`),
  loop: (input) => step(LOOPING, `${theClip(input)} up to bar ${input.end_bar}`),
  unloop: (input) => step(STOPPING, `the repeats of ${theClip(input)}`),
  create: (input) => step(MAKING, `${withArticle(String(input.track))} clip over ${barRange(input)}`),
  fade_in: (input) => step(CHANGING, `the fade in of ${theClip(input)}`),
  fade_out: (input) => step(CHANGING, `the fade out of ${theClip(input)}`),
  crossfade: (input) => step(CHANGING, `the crossfade after ${theClip(input)}`),
  import: (input) => step(ASKING, `you to pick audio to import at bar ${input.bar}${input.track ? ` onto ${input.track}` : ""}`),
});

const byOperation =
  (table: Record<string, Describe>, otherwise: Step): Describe =>
  (input) => {
    const operation = String(input.operation);
    return Object.hasOwn(table, operation) ? table[operation](input) : otherwise;
  };

const THE_VIEW = step(CHANGING, "the view");

const THE_LYRICS_LIST = step(READING, "the Lyrics list");

const LYRICS_LIST_USES: Record<string, Describe> = {
  list: () => THE_LYRICS_LIST,
  read: (input) => step(READING, input.version === -1 ? "the current lyrics" : "a version of the lyrics"),
  make_current: () => step(MAKING, "an earlier version of the lyrics current"),
};

const questionCount = (questions: unknown) => (Array.isArray(questions) && questions.length > 1 ? `${questions.length} questions` : "a question");

const ACTIVITY: Record<ChatToolName, Describe> = {
  read_region: (input) => step(READING, barRange(input)),
  plugin_controls: (input) => step(READING, `the controls of ${pluginPlace(input.place)} on ${input.track}`),
  write_notes: (input) => step(WRITING, `${input.track}, ${barRange(input)}${inVariation(input)}`),
  transform_notes: (input) =>
    input.target === "selection" ? step(CHANGING, "the selected notes") : step(CHANGING, `${input.track}, ${barRange(input)}`),
  put_words_on_notes: (input) =>
    input.target === "selection" ? step(PUTTING, "words on the selected notes") : step(PUTTING, `words on ${input.track}, ${barRange(input)}`),
  copy_bars: (input) => step(COPYING, `${copied(input)}${inVariation(input)}`),
  set_project: () => step(CHANGING, "the project"),
  change_track: byOperation(TRACK_CHANGES, THE_TRACKS),
  change_clip: byOperation(CLIP_CHANGES, THE_CLIPS),
  mix_track: (input) => step(SETTING, `how ${input.track} is heard`),
  set_view: () => THE_VIEW,
  set_notes_behind: () => THE_VIEW,
  pick_variation: (input) => step(PICKING, `variation ${input.variation}${input.track ? ` for ${input.track}` : ""}`),
  set_aside_proposals: (input) =>
    input.operation === "bring_back" ? step(BRINGING_BACK, "a proposal set aside") : step(LOOKING, "at the proposals set aside"),
  propose_lyrics: () => step(SHOWING, "lyrics"),
  lyrics_list: byOperation(LYRICS_LIST_USES, THE_LYRICS_LIST),
  offer_lines: () => step(FINDING, "other ways to sing a line"),
  ask_user: (input) => step(ASKING, `you ${questionCount(input.questions)}`),
  update_checklist: () => step(UPDATING, "the checklist"),
  look_at_window: () => step(LOOKING, "at the window"),
  remember: () => step(SHOWING, "a preference to remember"),
  export_track: (input) => step(ASKING, `where to save ${input.track} as MIDI`),
  restart_plugin: (input) => step(RESTARTING, `the plugins on ${effectsOwner(input.track)}`),
  check_lyric_stress: (input) => step(CHECKING, `the stress of the words on ${input.track}`),
  check_voice_leading: (input) => step(CHECKING, `the voice leading on ${tracksNamed(input.tracks)}`),
  voice_chords: (input) => step(VOICING, `the chords on ${input.track}`),
  suggest_substitutions: (input) => step(FINDING, `chords to stand in on ${input.track}`),
  rewrite_chords: (input) => step(REWRITING, `the chords on ${input.track}`),
  chart_in_numbers: (input) => step(READING, `the chords on ${input.track} as numbers`),
  write_from_numbers: (input) => step(WRITING, `chords from numbers on ${input.track}`),
  write_pattern: (input) => step(WRITING, `${patternNamed(input.pattern)} on ${input.track}`),
  find_schemata: (input) => step(LOOKING, `for galant schemata on ${tracksSaid(String(input.melody_track), String(input.bass_track))}`),
  insert_schema: (input) => step(WRITING, `${withArticle(schemaNamed(input.schema))} on ${tracksSaid(String(input.melody_track), String(input.bass_track))}`),
  check_mix: (input) => step(CHECKING, input.start_bar === 0 ? "the mix" : `the mix, ${barRange(input)}`),
  mark_word_stress: (input) => {
    if (input.action === "list") return step(LOOKING, "at your stress marks");
    if (input.action === "way") return input.way === "" ? step(LOOKING, `at the ways "${input.word}" is said`) : step(SETTING, `the way "${input.word}" is said`);
    if (input.action === "split" || input.action === "from_notes") return step(SETTING, `the syllables of "${input.word}" ${input.action === "split" ? "as you typed them" : "from its notes"}`);
    return step(input.action === "clear" ? REMOVING : SETTING, `your stress mark on "${input.word}"`);
  },
  set_the_tone: (input) => {
    if (input.operation === "swing_on" || input.operation === "swing_off") return step(SETTING, `the tone's swing switch ${input.operation === "swing_on" ? "on" : "off"}`);
    return input.operation === "again" ? step(SHOWING, "the tone the project keeps") : step(ASKING, "you to pick example songs for The tone");
  },
  set_lens: (input) => {
    if (input.lens === NO_LENS_WORD) return step(REMOVING, "the project's lens");
    return step(SETTING, `the project's lens to ${input.lens === BLEND_ID ? `a blend: ${partsNamed(input.parts)}` : lensOrSavedNamed(String(input.lens))}`);
  },
  save_lens: (input) => {
    const quoted = `"${String(input.name)}"`;
    const name = `your saved lens ${quoted}`;
    if (input.operation === "save") return step(SAVING, `a lens as ${quoted}: ${partsNamed(input.parts)}`);
    if (input.operation === "rename") return step(ASKING, `to rename ${name} to "${String(input.to)}"`);
    if (input.operation === "delete") return step(ASKING, `to delete ${name}`);
    if (input.operation === "start_new") return step(ASKING, "to start a new list of your saved lenses");
    return step(READING, "your saved lenses");
  },
};

const SHOWN_IN_THE_CHAT_ITSELF: ReadonlySet<string> = new Set<ChatToolName>(["update_checklist"]);

export const isListedAsAStep = (call: ToolCall) => !SHOWN_IN_THE_CHAT_ITSELF.has(call.name);

export const isChatToolName = (name: string): name is ChatToolName => Object.hasOwn(ACTIVITY, name);

function stepOf(call: ToolCall): Step {
  return isChatToolName(call.name) ? ACTIVITY[call.name]((call.input ?? {}) as ToolInput) : step(USING, call.name);
}

export function describeToolCall(call: ToolCall): string {
  const { verb, what } = stepOf(call);
  return `${verb.doing} ${what}…`;
}

const said: Record<ToolOutcome, (verb: Verb) => string> = {
  done: (verb) => verb.done,
  refused: (verb) => `Couldn't ${verb.bare}`,
};

export function stepWorded(call: ToolCall, outcome: ToolOutcome): string {
  const { verb, what } = stepOf(call);
  return `${said[outcome](verb)} ${what}`;
}
