import type { ToolCall } from "../model/provider";

export function describeToolCall(call: ToolCall): string {
  const input = (call.input ?? {}) as Record<string, unknown>;
  if (call.name === "read_region") return `Reading bars ${input.start_bar} to ${input.end_bar}…`;
  if (call.name === "write_notes") return `Writing notes for bars ${input.start_bar} to ${input.end_bar}…`;
  if (call.name === "transform_notes") {
    return input.target === "selection"
      ? "Changing the selected notes…"
      : `Changing the notes in bars ${input.start_bar} to ${input.end_bar}…`;
  }
  if (call.name === "copy_bars") {
    const copied =
      input.from_start_bar === input.from_end_bar ? `bar ${input.from_start_bar}` : `bars ${input.from_start_bar} to ${input.from_end_bar}`;
    return `Copying ${copied} to bar ${input.to_start_bar}${input.times === 1 ? "" : `, ${input.times} times`}…`;
  }
  if (call.name === "set_project") return "Changing the project…";
  if (call.name === "change_track") return "Changing the tracks…";
  if (call.name === "mix_track") return `Setting how ${input.track} is heard…`;
  if (call.name === "set_view" || call.name === "set_notes_behind") return "Changing the view…";
  return `Using ${call.name}…`;
}
