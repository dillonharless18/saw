import type { ToolCall } from "../model/provider";

type ToolInput = Record<string, unknown>;
type Describe = (input: ToolInput) => string;

const bars = (start: unknown, end: unknown) => (start === end ? `bar ${start}` : `bars ${start} to ${end}`);

const barRange = (input: ToolInput) => bars(input.start_bar, input.end_bar);

const timesOver = (input: ToolInput) => (input.times === 1 ? "" : `, ${input.times} times`);

const withArticle = (word: string) => `${/^[aeiou]/i.test(word) ? "an" : "a"} ${word}`;

function copiedFrom(input: ToolInput): string {
  const copied = bars(input.from_start_bar, input.from_end_bar);
  return input.every_track === false ? `${copied} of ${input.track}` : copied;
}

const TRACK_CHANGES: Record<string, Describe> = {
  add: (input) => (input.name ? `Adding a track called ${input.name}…` : `Adding ${withArticle(String(input.sound))} track…`),
  duplicate: (input) => `Duplicating ${input.track}…`,
  rename: (input) => `Renaming ${input.track} to ${input.name}…`,
  delete: (input) => `Deleting ${input.track}…`,
  set_sound: (input) => `Changing the sound of ${input.track} to ${input.sound}…`,
  set_glide: (input) => `Setting the glide on ${input.track}…`,
};

const theClip = (input: ToolInput) => `the ${input.track} clip in bar ${input.bar}`;

const onTrack = (input: ToolInput) => (input.to_track ? ` on ${input.to_track}` : "");

function resizedTo(input: ToolInput): string {
  if (!input.end_bar) return `start at bar ${input.start_bar}`;
  if (!input.start_bar) return `end at bar ${input.end_bar}`;
  return barRange(input);
}

const CLIP_CHANGES: Record<string, Describe> = {
  split: (input) => `Splitting the ${input.track} clip at bar ${input.bar}…`,
  rename: (input) => `Renaming ${theClip(input)} to ${input.name}…`,
  delete: (input) => `Deleting ${theClip(input)}…`,
  move: (input) => `Moving ${theClip(input)} to bar ${input.to_bar}${onTrack(input)}…`,
  duplicate: (input) => `Copying ${theClip(input)} to ${input.to_bar ? `bar ${input.to_bar}` : "just after it"}…`,
  resize: (input) => `Resizing ${theClip(input)} to ${resizedTo(input)}…`,
  create: (input) => `Making ${withArticle(String(input.track))} clip over ${barRange(input)}…`,
};

const byOperation =
  (table: Record<string, Describe>, otherwise: string): Describe =>
  (input) => {
    const operation = String(input.operation);
    return Object.hasOwn(table, operation) ? table[operation](input) : otherwise;
  };

const ACTIVITY: Record<string, Describe> = {
  read_region: (input) => `Reading ${barRange(input)}…`,
  write_notes: (input) => `Writing ${input.track}, ${barRange(input)}…`,
  transform_notes: (input) =>
    input.target === "selection" ? "Changing the selected notes…" : `Changing ${input.track}, ${barRange(input)}…`,
  copy_bars: (input) => `Copying ${copiedFrom(input)} to bar ${input.to_start_bar}${timesOver(input)}…`,
  set_project: () => "Changing the project…",
  change_track: byOperation(TRACK_CHANGES, "Changing the tracks…"),
  change_clip: byOperation(CLIP_CHANGES, "Changing the clips…"),
  mix_track: (input) => `Setting how ${input.track} is heard…`,
  set_view: () => "Changing the view…",
  set_notes_behind: () => "Changing the view…",
  pick_variation: (input) => `Picking variation ${input.variation}${input.track ? ` for ${input.track}` : ""}…`,
  set_aside_proposals: (input) =>
    input.operation === "bring_back" ? "Bringing back a proposal set aside…" : "Looking at the proposals set aside…",
};

export function describeToolCall(call: ToolCall): string {
  const describe = Object.hasOwn(ACTIVITY, call.name) ? ACTIVITY[call.name] : null;
  return describe ? describe((call.input ?? {}) as ToolInput) : `Using ${call.name}…`;
}
