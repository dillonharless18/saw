import type { ToolCall } from "../model/provider";

type ToolInput = Record<string, unknown>;

interface Verb {
  doing: string;
  done: string;
}

interface Step {
  verb: Verb;
  what: string;
}

type Describe = (input: ToolInput) => Step;

const verb = (doing: string, done: string): Verb => ({ doing, done });

const READING = verb("Reading", "Read");
const WRITING = verb("Writing", "Wrote");
const CHANGING = verb("Changing", "Changed");
const COPYING = verb("Copying", "Copied");
const ADDING = verb("Adding", "Added");
const DUPLICATING = verb("Duplicating", "Duplicated");
const RENAMING = verb("Renaming", "Renamed");
const DELETING = verb("Deleting", "Deleted");
const SETTING = verb("Setting", "Set");
const SPLITTING = verb("Splitting", "Split");
const MOVING = verb("Moving", "Moved");
const RESIZING = verb("Resizing", "Resized");
const MAKING = verb("Making", "Made");
const PICKING = verb("Picking", "Picked");
const BRINGING_BACK = verb("Bringing back", "Brought back");
const LOOKING = verb("Looking", "Looked");
const USING = verb("Using", "Used");

const step = (verb: Verb, what: string): Step => ({ verb, what });

const bars = (start: unknown, end: unknown) => (start === end ? `bar ${start}` : `bars ${start} to ${end}`);

const barRange = (input: ToolInput) => bars(input.start_bar, input.end_bar);

const timesOver = (input: ToolInput) => (input.times === 1 ? "" : `, ${input.times} times`);

const withArticle = (word: string) => `${/^[aeiou]/i.test(word) ? "an" : "a"} ${word}`;

function copiedFrom(input: ToolInput): string {
  const copied = bars(input.from_start_bar, input.from_end_bar);
  return input.every_track !== true ? `${copied} of ${input.track}` : copied;
}

const TRACK_CHANGES: Record<string, Describe> = {
  add: (input) => step(ADDING, input.name ? `a track called ${input.name}` : `${withArticle(String(input.sound))} track`),
  duplicate: (input) => step(DUPLICATING, `${input.track}`),
  rename: (input) => step(RENAMING, `${input.track} to ${input.name}`),
  delete: (input) => step(DELETING, `${input.track}`),
  set_sound: (input) => step(CHANGING, `the sound of ${input.track} to ${input.sound}`),
  set_glide: (input) => step(SETTING, `the glide on ${input.track}`),
};

const theClip = (input: ToolInput) => `the ${input.track} clip in bar ${input.bar}`;

const onTrack = (input: ToolInput) => (input.to_track ? ` on ${input.to_track}` : "");

function resizedTo(input: ToolInput): string {
  if (!input.end_bar) return `start at bar ${input.start_bar}`;
  if (!input.start_bar) return `end at bar ${input.end_bar}`;
  return barRange(input);
}

const CLIP_CHANGES: Record<string, Describe> = {
  split: (input) => step(SPLITTING, `the ${input.track} clip at bar ${input.bar}`),
  rename: (input) => step(RENAMING, `${theClip(input)} to ${input.name}`),
  delete: (input) => step(DELETING, theClip(input)),
  move: (input) => step(MOVING, `${theClip(input)} to bar ${input.to_bar}${onTrack(input)}`),
  duplicate: (input) => step(COPYING, `${theClip(input)} to ${input.to_bar ? `bar ${input.to_bar}` : "just after it"}`),
  resize: (input) => step(RESIZING, `${theClip(input)} to ${resizedTo(input)}`),
  create: (input) => step(MAKING, `${withArticle(String(input.track))} clip over ${barRange(input)}`),
};

const byOperation =
  (table: Record<string, Describe>, otherwise: Step): Describe =>
  (input) => {
    const operation = String(input.operation);
    return Object.hasOwn(table, operation) ? table[operation](input) : otherwise;
  };

const THE_VIEW = step(CHANGING, "the view");

const ACTIVITY: Record<string, Describe> = {
  read_region: (input) => step(READING, barRange(input)),
  write_notes: (input) => step(WRITING, `${input.track}, ${barRange(input)}`),
  transform_notes: (input) =>
    input.target === "selection" ? step(CHANGING, "the selected notes") : step(CHANGING, `${input.track}, ${barRange(input)}`),
  copy_bars: (input) => step(COPYING, `${copiedFrom(input)} to bar ${input.to_start_bar}${timesOver(input)}`),
  set_project: () => step(CHANGING, "the project"),
  change_track: byOperation(TRACK_CHANGES, step(CHANGING, "the tracks")),
  change_clip: byOperation(CLIP_CHANGES, step(CHANGING, "the clips")),
  mix_track: (input) => step(SETTING, `how ${input.track} is heard`),
  set_view: () => THE_VIEW,
  set_notes_behind: () => THE_VIEW,
  pick_variation: (input) => step(PICKING, `variation ${input.variation}${input.track ? ` for ${input.track}` : ""}`),
  set_aside_proposals: (input) =>
    input.operation === "bring_back" ? step(BRINGING_BACK, "a proposal set aside") : step(LOOKING, "at the proposals set aside"),
};

function stepOf(call: ToolCall): Step {
  const describe = Object.hasOwn(ACTIVITY, call.name) ? ACTIVITY[call.name] : null;
  return describe ? describe((call.input ?? {}) as ToolInput) : step(USING, call.name);
}

export function describeToolCall(call: ToolCall): string {
  const { verb, what } = stepOf(call);
  return `${verb.doing} ${what}…`;
}

export function stepDone(call: ToolCall): string {
  const { verb, what } = stepOf(call);
  return `${verb.done} ${what}`;
}
