import type { ToolCall } from "../model/provider";

type ToolInput = Record<string, unknown>;

const barRange = (input: ToolInput) => `bars ${input.start_bar} to ${input.end_bar}`;

function copiedBars(input: ToolInput): string {
  return input.from_start_bar === input.from_end_bar
    ? `bar ${input.from_start_bar}`
    : `bars ${input.from_start_bar} to ${input.from_end_bar}`;
}

const timesOver = (input: ToolInput) => (input.times === 1 ? "" : `, ${input.times} times`);

const ACTIVITY: Record<string, (input: ToolInput) => string> = {
  read_region: (input) => `Reading ${barRange(input)}…`,
  write_notes: (input) => `Writing notes for ${barRange(input)}…`,
  transform_notes: (input) =>
    input.target === "selection" ? "Changing the selected notes…" : `Changing the notes in ${barRange(input)}…`,
  copy_bars: (input) => `Copying ${copiedBars(input)} to bar ${input.to_start_bar}${timesOver(input)}…`,
  set_project: () => "Changing the project…",
  change_track: () => "Changing the tracks…",
  change_clip: () => "Changing the clips…",
  mix_track: (input) => `Setting how ${input.track} is heard…`,
  set_view: () => "Changing the view…",
  set_notes_behind: () => "Changing the view…",
};

export function describeToolCall(call: ToolCall): string {
  const describe = Object.hasOwn(ACTIVITY, call.name) ? ACTIVITY[call.name] : null;
  return describe ? describe((call.input ?? {}) as ToolInput) : `Using ${call.name}…`;
}
