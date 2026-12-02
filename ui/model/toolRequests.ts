import type { BarsCopy, Bridge, ClipChange, MixChange, NoteRef, NotesTransform, NotesWrite, NoteTransform, ProjectSettings, RecordInput, TrackChange } from "../bridge";
import type { Bars, ViewChange } from "../viewChange";

export type Checked<Request> = { readonly request: Request } | { readonly refusal: string };

const refused = (refusal: string) => ({ refusal });

export type Joining<Request> = Omit<Request, "into"> & { readonly extend: boolean };

export const SUMMARY_EXAMPLE = "A four-on-the-floor kick with off-beat hats, busier in bar 8.";

const NOT_IN_USE = 0;
export const LEAVE_VOLUME = -1;
export const NO_SOUND = "none";
export const UNCHANGED = "unchanged";
export const SWITCH = ["on", "off", UNCHANGED] as const;

const fieldsOf = (input: unknown) => (input ?? {}) as Record<string, unknown>;

function fieldsInUse(input: unknown, unusedValues: Readonly<Record<string, number | string>>, switchFields: readonly string[]): Record<string, unknown> {
  const fields = { ...fieldsOf(input) };
  for (const [name, unused] of Object.entries(unusedValues)) {
    if (saysNotInUse(fields[name], unused)) fields[name] = null;
  }
  for (const name of switchFields) fields[name] = switchSays(fields[name]);
  return fields;
}

interface Reading {
  readonly unused: Readonly<Record<string, number | string>>;
  readonly switches?: readonly string[];
}

const EVERY_PITCH = "";

const READING = {
  read_region: { unused: {} },
  write_notes: { unused: { variation: "" } },
  copy_bars: { unused: { track: "", variation: "" } },
  transform_notes: {
    unused: { track: "", start_bar: NOT_IN_USE, end_bar: NOT_IN_USE, semitones: NOT_IN_USE, count: NOT_IN_USE, velocity: NOT_IN_USE, percent: NOT_IN_USE },
  },
  set_project: {
    unused: {
      length_bars: NOT_IN_USE,
      cycle_start_bar: NOT_IN_USE,
      cycle_end_bar: NOT_IN_USE,
      cycle_start_beat: NOT_IN_USE,
      cycle_end_beat: NOT_IN_USE,
      tempo_bpm: NOT_IN_USE,
      key_root: UNCHANGED,
      key_scale: UNCHANGED,
    },
  },
  change_track: { unused: { track: "", name: "", sound: NO_SOUND } },
  change_clip: {
    unused: { track: "", bar: NOT_IN_USE, name: "", to_bar: NOT_IN_USE, start_bar: NOT_IN_USE, end_bar: NOT_IN_USE, to_track: "" },
  },
  mix_track: { unused: { volume: LEAVE_VOLUME }, switches: ["muted", "soloed"] },
  set_view: {
    unused: {
      track: "",
      grid: UNCHANGED,
      show_start_bar: NOT_IN_USE,
      show_end_bar: NOT_IN_USE,
      select: UNCHANGED,
      select_start_bar: NOT_IN_USE,
      select_end_bar: NOT_IN_USE,
      select_notes: "",
      select_pitches: EVERY_PITCH,
      record_input: UNCHANGED,
    },
    switches: ["key_snap"],
  },
  set_notes_behind: { unused: { track: "" }, switches: ["all", "on_others", "others_here"] },
  set_aside_proposals: { unused: { proposal: NOT_IN_USE } },
  pick_variation: { unused: { track: "" } },
} as const satisfies Record<string, Reading>;

export type ToolName = keyof typeof READING;

export function fieldsReadFor(tool: ToolName, input: unknown): Record<string, unknown> {
  const { unused, switches = [] }: Reading = READING[tool];
  return fieldsInUse(input, unused, switches);
}

export const saidOf = (input: unknown) => String(JSON.stringify(input));

const isText = (value: unknown): value is string => typeof value === "string";

const isBlank = (value: unknown) => isText(value) && value.trim() === "";

const saysNotInUse = (value: unknown, unused: number | string) =>
  value === undefined || value === unused || (unused === "" && isBlank(value));

const SWITCH_SAYS: Readonly<Record<(typeof SWITCH)[number], boolean | null>> = { on: true, off: false, [UNCHANGED]: null };

const isSwitchWord = (value: unknown): value is (typeof SWITCH)[number] => isText(value) && Object.hasOwn(SWITCH_SAYS, value);

const switchSays = (word: unknown) => (isSwitchWord(word) ? SWITCH_SAYS[word] : (word ?? null));

const TICKS_PER_QUARTER = 960;

export const STEP_TICKS: Record<string, number> = {
  "1/4": TICKS_PER_QUARTER,
  "1/8": TICKS_PER_QUARTER / 2,
  "1/16": TICKS_PER_QUARTER / 4,
  "1/32": TICKS_PER_QUARTER / 8,
};

export const MIN_VELOCITY = 1;
export const MAX_VELOCITY = 127;

export const MAX_VELOCITY_CHANGE = MAX_VELOCITY - MIN_VELOCITY;

export const OPERATIONS = [
  "transpose",
  "quantise",
  "snap_ends",
  "set_velocity",
  "scale_velocity",
  "change_velocity",
  "move",
  "set_length",
  "change_length",
  "scale_length",
  "shift_pad",
] as const;

export const MAX_STEPS = 32_000;

export const MAX_BARS = 999;

export const NO_KEY = "none";

export const TRACK_OPERATIONS = ["add", "duplicate", "rename", "delete", "set_sound", "set_glide"] as const;

export const MOST_GLIDE_MS = 1000;

export const CLIP_OPERATIONS = ["split", "rename", "delete", "move", "duplicate", "resize", "create"] as const;

export const FULL_VOLUME = 100;

export interface Listed {
  readonly id: string;
  readonly name: string;
}

export const idsWithNames = (items: readonly Listed[]) => items.map((item) => `${item.id} (${item.name})`).join(", ");

export const RECORD_INPUTS: readonly RecordInput[] = ["keys", "voice"];

export const SET_ASIDE_OPERATIONS = ["list", "bring_back"] as const;

export type SetAsideRequest = { readonly operation: "list" } | { readonly operation: "bring_back"; readonly proposal: number };

export interface VariationPick {
  readonly track: string;
  readonly variation: string;
}

export type TransformAsked = (
  | { readonly target: "selection"; readonly transform: NoteTransform }
  | { readonly target: "bars"; readonly track: string; readonly startBar: number; readonly endBar: number; readonly transform: NoteTransform }
) & { readonly summary: string };

export type ViewAsked = Pick<ViewChange, "track" | "gridTicks" | "bars" | "select" | "recordInput" | "keySnap">;

export type NotesBehindAsked = Pick<ViewChange, "behindAll" | "behindTrack" | "onOthers" | "othersHere">;

export interface ToolRequests {
  read_region: Bars;
  write_notes: Joining<NotesWrite>;
  copy_bars: Joining<BarsCopy>;
  transform_notes: TransformAsked;
  set_project: ProjectSettings;
  change_track: TrackChange;
  change_clip: ClipChange;
  mix_track: MixChange;
  set_view: ViewAsked;
  set_notes_behind: NotesBehindAsked;
  set_aside_proposals: SetAsideRequest;
  pick_variation: VariationPick;
}

export async function askedOf<Tool extends ToolName>(bridge: Pick<Bridge, "toolRequest">, tool: Tool, input: unknown): Promise<ToolRequests[Tool]> {
  return (await bridge.toolRequest(tool, fieldsReadFor(tool, input), saidOf(input))) as ToolRequests[Tool];
}

export function notesToTransform(asked: TransformAsked, selected: readonly NoteRef[]): Checked<NotesTransform> {
  if (asked.target === "bars") {
    const { track, startBar, endBar, transform, summary } = asked;
    return { request: { notes: null, track, startBar, endBar, transform, summary } };
  }
  if (selected.length === 0) {
    return refused(
      'INVALID_INPUT: nothing is selected, so there is no selection to transform. Use target "bars" with a ' +
        "track and a range of bars.",
    );
  }
  return { request: { notes: [...selected], track: null, startBar: null, endBar: null, transform: asked.transform, summary: asked.summary } };
}
