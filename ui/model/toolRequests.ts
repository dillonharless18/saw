import type { BarsCopy, ClipChange, MixChange, NoteRef, NotesTransform, NotesWrite, NoteTransform, ProjectSettings, RecordInput, TrackChange } from "../bridge";
import { NOTE_NAMES } from "../pianoRoll/noteText";
import { NO_VIEW_CHANGE, type Bars, type ViewChange } from "../viewChange";
import { changeFrom, operationsChecking, type Operation } from "./operationFields";

export type Checked<Request> = { readonly request: Request } | { readonly refusal: string };

const refused = (refusal: string) => ({ refusal });

const refusedQuoting = (input: unknown, needs: string) => refused(`${needs} Got ${JSON.stringify(input)}`);

export type Joining<Request> = Omit<Request, "into"> & { readonly extend: boolean };

const MOST_A_BAR_NUMBER_HOLDS = 0xffff_ffff;
const MOST_A_BEAT_NUMBER_HOLDS = 0xffff_ffff;
const MOST_A_PROPOSAL_NUMBER_HOLDS = 0xffff_ffff;

const NOT_IN_USE = 0;
export const LEAVE_VOLUME = -1;
export const NO_SOUND = "none";
export const UNCHANGED = "unchanged";
export const SWITCH = ["on", "off", UNCHANGED] as const;

const fieldsOf = (input: unknown) => (input ?? {}) as Record<string, unknown>;

function fieldsInUse(input: unknown, unusedValues: Record<string, number | string>, switchFields: readonly string[] = []): Record<string, unknown> {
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

function fieldsReadFor(tool: ToolName, input: unknown): Record<string, unknown> {
  const { unused, switches = [] }: Reading = READING[tool];
  return fieldsInUse(input, unused, switches);
}

const isText = (value: unknown): value is string => typeof value === "string";

const isBoolean = (value: unknown): value is boolean => typeof value === "boolean";

const isBlank = (value: unknown) => isText(value) && value.trim() === "";

const saysNotInUse = (value: unknown, unused: number | string) =>
  value === undefined || value === unused || (unused === "" && isBlank(value));

const SWITCH_SAYS: Readonly<Record<(typeof SWITCH)[number], boolean | null>> = { on: true, off: false, [UNCHANGED]: null };

const isSwitchWord = (value: unknown): value is (typeof SWITCH)[number] => isText(value) && Object.hasOwn(SWITCH_SAYS, value);

const switchSays = (word: unknown) => (isSwitchWord(word) ? SWITCH_SAYS[word] : (word ?? null));

const isWhole = (value: unknown): value is number => typeof value === "number" && Number.isInteger(value);

const orNull =
  <T>(is: (value: unknown) => value is T) =>
  (value: unknown): value is T | null =>
    value === null || is(value);

const wholeFromOneUpTo =
  (most: number) =>
  (value: unknown): value is number =>
    isWhole(value) && value >= 1 && value <= most;

const isBarNumber = wholeFromOneUpTo(MOST_A_BAR_NUMBER_HOLDS);

const isBeatNumber = wholeFromOneUpTo(MOST_A_BEAT_NUMBER_HOLDS);

const isProposalNumber = wholeFromOneUpTo(MOST_A_PROPOSAL_NUMBER_HOLDS);

const TICKS_PER_QUARTER = 960;

export const STEP_TICKS: Record<string, number> = {
  "1/4": TICKS_PER_QUARTER,
  "1/8": TICKS_PER_QUARTER / 2,
  "1/16": TICKS_PER_QUARTER / 4,
  "1/32": TICKS_PER_QUARTER / 8,
};

export const MIN_VELOCITY = 1;
export const MAX_VELOCITY = 127;

const MAX_SEMITONES = 127;
const MAX_PERCENT = MAX_VELOCITY * 100;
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

const isStepName = (value: unknown): value is string => isText(value) && Object.hasOwn(STEP_TICKS, value);

const transformOperation = operationsChecking({ semitones: isWhole, step: isStepName, count: isWhole, velocity: isWhole, percent: isWhole });

interface TransformOperation extends Operation<NoteTransform> {
  readonly values: string;
}

const isCountEitherWay = ({ count }: { count: number }) => count !== 0 && Math.abs(count) <= MAX_STEPS;
const isPercent = ({ percent }: { percent: number }) => percent > 0 && percent <= MAX_PERCENT;
const PERCENT_VALUES = "a whole number above 0";
const STEP_NAMES = Object.keys(STEP_TICKS).join(", ");

export const TRANSFORM_OPERATION_TABLE: Record<(typeof OPERATIONS)[number], TransformOperation> = {
  transpose: {
    ...transformOperation(
      { semitones: "needed" },
      ({ semitones }) => ({ type: "transpose", semitones }),
      ({ semitones }) => semitones !== 0 && Math.abs(semitones) <= MAX_SEMITONES,
    ),
    values: `a whole number, not 0, at most ${MAX_SEMITONES} either way`,
  },
  quantise: {
    ...transformOperation({ step: "needed" }, ({ step }) => ({ type: "quantise", stepTicks: STEP_TICKS[step] })),
    values: STEP_NAMES,
  },
  snap_ends: {
    ...transformOperation({ step: "needed" }, ({ step }) => ({ type: "snapEnds", stepTicks: STEP_TICKS[step] })),
    values: STEP_NAMES,
  },
  set_velocity: {
    ...transformOperation(
      { velocity: "needed" },
      ({ velocity }) => ({ type: "setVelocity", velocity }),
      ({ velocity }) => velocity >= MIN_VELOCITY && velocity <= MAX_VELOCITY,
    ),
    values: `${MIN_VELOCITY} to ${MAX_VELOCITY}`,
  },
  scale_velocity: {
    ...transformOperation({ percent: "needed" }, ({ percent }) => ({ type: "scaleVelocity", percent }), isPercent),
    values: PERCENT_VALUES,
  },
  change_velocity: {
    ...transformOperation(
      { velocity: "needed" },
      ({ velocity }) => ({ type: "changeVelocity", amount: velocity }),
      ({ velocity }) => velocity !== 0 && Math.abs(velocity) <= MAX_VELOCITY_CHANGE,
    ),
    values: `a whole number, not 0, at most ${MAX_VELOCITY_CHANGE} either way, negative for softer`,
  },
  move: {
    ...transformOperation({ step: "needed", count: "needed" }, ({ step, count }) => ({ type: "move", ticks: count * STEP_TICKS[step] }), isCountEitherWay),
    values: "a whole number, not 0, negative for earlier",
  },
  set_length: {
    ...transformOperation(
      { step: "needed", count: "needed" },
      ({ step, count }) => ({ type: "setLength", ticks: count * STEP_TICKS[step] }),
      ({ count }) => count >= 1 && count <= MAX_STEPS,
    ),
    values: "a whole number from 1",
  },
  change_length: {
    ...transformOperation(
      { step: "needed", count: "needed" },
      ({ step, count }) => ({ type: "changeLength", ticks: count * STEP_TICKS[step] }),
      isCountEitherWay,
    ),
    values: "a whole number, not 0, negative for shorter",
  },
  scale_length: {
    ...transformOperation({ percent: "needed" }, ({ percent }) => ({ type: "scaleLength", percent }), isPercent),
    values: PERCENT_VALUES,
  },
  shift_pad: {
    ...transformOperation({ count: "needed" }, ({ count }) => ({ type: "shiftPad", pads: count }), isCountEitherWay),
    values: "a whole number, not 0, negative for down",
  },
};

const saidAsList = (items: readonly string[]) => `${items.slice(0, -1).join(", ")}, or ${items[items.length - 1]}`;

const OPERATIONS_SAID = saidAsList(
  OPERATIONS.map((operation) => {
    const { fields, values } = TRANSFORM_OPERATION_TABLE[operation];
    return `${operation} with ${fields.join(" and ")} (${values})`;
  }),
);

export const MAX_BARS = 999;

const isNumber = (value: unknown): value is number => typeof value === "number" && Number.isFinite(value);

export const NO_KEY = "none";

export const TRACK_OPERATIONS = ["add", "duplicate", "rename", "delete", "set_sound", "set_glide"] as const;

const isName = (value: unknown): value is string => isText(value) && value.trim() !== "";

export const MOST_GLIDE_MS = 1000;

const isGlideMs = (value: unknown): value is number => isWhole(value) && value >= 0 && value <= MOST_GLIDE_MS;

const trackOperation = operationsChecking({ track: isName, name: isName, sound: isName, amount: isGlideMs });

const trimmed = (name: string | null) => (name === null ? null : name.trim());

const TRACK_OPERATION_TABLE: Record<(typeof TRACK_OPERATIONS)[number], Operation<TrackChange>> = {
  add: trackOperation({ name: "optional", sound: "needed" }, ({ name, sound }) => ({ type: "add", name: trimmed(name), sound })),
  duplicate: trackOperation({ track: "needed", name: "optional" }, ({ track, name }) => ({ type: "duplicate", track, name: trimmed(name) })),
  rename: trackOperation({ track: "needed", name: "needed" }, ({ track, name }) => ({ type: "rename", track, name: name.trim() })),
  delete: trackOperation({ track: "needed" }, ({ track }) => ({ type: "delete", track })),
  set_sound: trackOperation({ track: "needed", sound: "needed" }, ({ track, sound }) => ({ type: "setSound", track, sound })),
  set_glide: trackOperation({ track: "needed", amount: "needed" }, ({ track, amount }) => ({ type: "setGlide", track, ms: amount })),
};

export const CLIP_OPERATIONS = ["split", "rename", "delete", "move", "duplicate", "resize", "create"] as const;

const clipOperation = operationsChecking({
  track: isName,
  bar: isBarNumber,
  name: isName,
  to_bar: isBarNumber,
  start_bar: isBarNumber,
  end_bar: isBarNumber,
  to_track: isName,
});

const CLIP_OPERATION_TABLE: Record<(typeof CLIP_OPERATIONS)[number], Operation<ClipChange>> = {
  split: clipOperation({ track: "needed", bar: "needed" }, ({ track, bar }) => ({ type: "split", track, bar })),
  rename: clipOperation({ track: "needed", bar: "needed", name: "needed" }, ({ track, bar, name }) => ({ type: "rename", track, bar, name: name.trim() })),
  delete: clipOperation({ track: "needed", bar: "needed" }, ({ track, bar }) => ({ type: "delete", track, bar })),
  move: clipOperation({ track: "needed", bar: "needed", to_bar: "needed", to_track: "optional" }, ({ track, bar, to_bar, to_track }) => ({
    type: "move",
    track,
    bar,
    toBar: to_bar,
    toTrack: trimmed(to_track),
  })),
  duplicate: clipOperation({ track: "needed", bar: "needed", to_bar: "optional" }, ({ track, bar, to_bar }) => ({ type: "duplicate", track, bar, toBar: to_bar })),
  resize: clipOperation(
    { track: "needed", bar: "needed", start_bar: "optional", end_bar: "optional" },
    ({ track, bar, start_bar, end_bar }) => ({ type: "resize", track, bar, startBar: start_bar, endBar: end_bar }),
  ),
  create: clipOperation(
    { track: "needed", start_bar: "needed", end_bar: "needed", name: "optional" },
    ({ track, start_bar, end_bar, name }) => ({ type: "create", track, startBar: start_bar, endBar: end_bar, name: trimmed(name) ?? "" }),
    ({ start_bar, end_bar }) => end_bar >= start_bar,
  ),
};

export function changeClipRequest(input: unknown): Checked<ClipChange> {
  const { operation, ...fields } = fieldsReadFor("change_clip", input);
  const change = changeFrom(CLIP_OPERATION_TABLE, operation, fields);
  if (!change) {
    return refusedQuoting(
      input,
      "INVALID_INPUT: change_clip needs operation with what it acts on: split with track (its name) and bar " +
        "(a whole number from 1, the bar the second part starts at), rename with track, bar (any bar the clip plays) " +
        `and name (not empty), delete with track and bar (any bar the clip plays), move with track, bar (any bar the clip ` +
        `plays), to_bar (a whole number from 1, the bar its first bar moves to) and to_track (the track it moves to, or "" for its own), duplicate with track, bar (any bar the ` +
        `clip plays) and to_bar (the copy's first bar, or 0 for straight after the clip), resize with track, bar (any bar ` +
        `the clip plays), start_bar (its new first bar, or 0 to keep its start) and end_bar (its new last bar, or 0 to keep its end), or ` +
        `create with track, start_bar and ` +
        `end_bar (whole numbers from 1, the end not before the start) and name ("" for the track's name).`,
    );
  }
  return { request: change };
}

export const FULL_VOLUME = 100;
const MOST_A_VOLUME_HOLDS = 255;

const MALFORMED = "malformed";

type Malformed = typeof MALFORMED;

const barsNamed = (startBar: unknown, endBar: unknown) => startBar !== null || endBar !== null;

function barsOf(startBar: unknown, endBar: unknown): Bars | null | Malformed {
  if (!barsNamed(startBar, endBar)) return null;
  return isBarNumber(startBar) && isBarNumber(endBar) && startBar <= endBar ? { startBar, endBar } : MALFORMED;
}

export function readRegionRequest(input: unknown): Checked<Bars> {
  const { start_bar, end_bar } = fieldsReadFor("read_region", input);
  if (!isBarNumber(start_bar) || !isBarNumber(end_bar)) {
    return refused(`INVALID_INPUT: start_bar and end_bar must be whole numbers from 1, got ${JSON.stringify(input)}`);
  }
  return { request: { startBar: start_bar, endBar: end_bar } };
}

const isLabelOrNone = orNull(isText);

export function writeNotesRequest(input: unknown): Checked<Joining<NotesWrite>> {
  const { track, start_bar, end_bar, notes, variation, extend = false } = fieldsReadFor("write_notes", input);
  if (
    !isText(track) ||
    !isText(notes) ||
    !isBarNumber(start_bar) ||
    !isBarNumber(end_bar) ||
    !isLabelOrNone(variation) ||
    !isBoolean(extend)
  ) {
    return refusedQuoting(
      input,
      "INVALID_INPUT: write_notes needs track (text), start_bar and end_bar (whole numbers from 1), " +
        "notes (text, one note per line), variation (a short label, or empty for none) and extend (true or false).",
    );
  }
  return { request: { track, startBar: start_bar, endBar: end_bar, notes, variation: trimmed(variation), extend } };
}

const isTimes = (value: unknown): value is number => isWhole(value) && value >= 1 && value <= MAX_BARS;

const isTrackIfNeeded = (track: unknown, needed: boolean): track is string | null => (needed ? isName(track) : track === null);

export function copyBarsRequest(input: unknown): Checked<Joining<BarsCopy>> {
  const {
    track,
    every_track = false,
    from_start_bar,
    from_end_bar,
    to_start_bar,
    times,
    variation,
    extend = false,
  } = fieldsReadFor("copy_bars", input);
  if (
    !isBoolean(every_track) ||
    !isTrackIfNeeded(track, !every_track) ||
    !isBarNumber(from_start_bar) ||
    !isBarNumber(from_end_bar) ||
    !isBarNumber(to_start_bar) ||
    !isTimes(times) ||
    !isLabelOrNone(variation) ||
    !isBoolean(extend)
  ) {
    return refusedQuoting(
      input,
      'INVALID_INPUT: copy_bars needs track (its name) with every_track false, or track "" with every_track true; from_start_bar, from_end_bar ' +
        `and to_start_bar (whole numbers from 1), times (a whole number from 1 to ${MAX_BARS}), variation (a ` +
        `label, or empty for none) and extend (true or false).`,
    );
  }
  return {
    request: {
      track,
      fromStartBar: from_start_bar,
      fromEndBar: from_end_bar,
      toStartBar: to_start_bar,
      times,
      variation: trimmed(variation),
      extend,
    },
  };
}

interface BarsOfATrack {
  readonly track: string;
  readonly startBar: number;
  readonly endBar: number;
}

function notesTargeted(target: unknown, track: unknown, startBar: unknown, endBar: unknown): "selection" | BarsOfATrack | null {
  if (target === "selection") return "selection";
  if (target === "bars" && isText(track) && isBarNumber(startBar) && isBarNumber(endBar)) return { track, startBar, endBar };
  return null;
}

export function transformNotesRequest(input: unknown, selected: readonly NoteRef[]): Checked<NotesTransform> {
  const { target, track, start_bar, end_bar, operation, ...fields } = fieldsReadFor("transform_notes", input);
  const transform = changeFrom(TRANSFORM_OPERATION_TABLE, operation, fields);
  const targeted = notesTargeted(target, track, start_bar, end_bar);
  if (!transform || !targeted) {
    return refusedQuoting(
      input,
      'INVALID_INPUT: transform_notes needs target ("selection", or "bars" with track, start_bar and end_bar), ' +
        `and operation with its own value: ${OPERATIONS_SAID}; count is at most ${MAX_STEPS} either way.`,
    );
  }
  if (targeted !== "selection") return { request: { notes: null, ...targeted, transform } };
  if (selected.length === 0) {
    return refused(
      'INVALID_INPUT: nothing is selected, so there is no selection to transform. Use target "bars" with a ' +
        "track and a range of bars.",
    );
  }
  return { request: { notes: [...selected], track: null, startBar: null, endBar: null, transform } };
}

const isBarOrNone = orNull(isBarNumber);

const isTempoOrNone = orNull(isNumber);

export interface Listed {
  readonly id: string;
  readonly name: string;
}

export const idsWithNames = (items: readonly Listed[]) => items.map((item) => `${item.id} (${item.name})`).join(", ");

const isKnown = (id: string, known: readonly Listed[]) => known.length === 0 || known.some((each) => each.id === id);

const noneAsked = (...values: unknown[]) => values.every((value) => value === null);

type CycleAsked = Pick<ProjectSettings, "cycleStartBar" | "cycleEndBar" | "cycleStartBeat" | "cycleEndBeat">;

const CYCLE_LEFT: CycleAsked = { cycleStartBar: null, cycleEndBar: null, cycleStartBeat: null, cycleEndBeat: null };

const isBeatOrNone = orNull(isBeatNumber);

function cycleAsked({
  cycle_start_bar: startBar,
  cycle_end_bar: endBar,
  cycle_start_beat: startBeat,
  cycle_end_beat: endBeat,
}: Record<string, unknown>): CycleAsked | null {
  if (noneAsked(startBar, endBar, startBeat, endBeat)) return CYCLE_LEFT;
  if (!isBarNumber(startBar) || !isBarNumber(endBar) || !isBeatOrNone(startBeat) || !isBeatOrNone(endBeat)) return null;
  return { cycleStartBar: startBar, cycleEndBar: endBar, cycleStartBeat: startBeat, cycleEndBeat: endBeat };
}

type KeyAsked = Pick<ProjectSettings, "key" | "clearKey">;

const KEY_LEFT: KeyAsked = { key: null, clearKey: false };

const KEY_CLEARED: KeyAsked = { key: null, clearKey: true };

function keyWithoutAScale(root: unknown): KeyAsked | null {
  if (root === null) return KEY_LEFT;
  return root === NO_KEY ? KEY_CLEARED : null;
}

function keyAsked(root: unknown, scale: unknown): KeyAsked | null {
  if (scale === null) return keyWithoutAScale(root);
  const note = NOTE_NAMES.findIndex((name) => name === root);
  return note >= 0 && isText(scale) ? { key: { root: note, scale }, clearKey: false } : null;
}

const asksForAnySetting = ({ lengthBars, cycleStartBar, tempoBpm, key, clearKey }: ProjectSettings) =>
  lengthBars !== null || cycleStartBar !== null || tempoBpm !== null || key !== null || clearKey;

const SET_PROJECT_NEEDS =
  "INVALID_INPUT: set_project needs at least one of length_bars (a whole number from 1), " +
  "cycle_start_bar with cycle_end_bar (whole numbers from 1, both or neither; with them, cycle_start_beat and " +
  "cycle_end_beat, whole numbers from 1, for a cycle that starts or ends inside a bar), tempo_bpm (a number) and " +
  `the key (key_root, one of ${NOTE_NAMES.join(" ")}, with key_scale; or key_root "${NO_KEY}" with ` +
  `key_scale "${UNCHANGED}"); 0 leaves a setting alone, and "${UNCHANGED}" leaves the key alone.`;

function settingsAsked(asked: Record<string, unknown>): ProjectSettings | null {
  const { length_bars, tempo_bpm, key_root, key_scale } = asked;
  const cycle = cycleAsked(asked);
  const key = keyAsked(key_root, key_scale);
  if (!isBarOrNone(length_bars) || !isTempoOrNone(tempo_bpm) || !cycle || !key) return null;
  return { lengthBars: length_bars, ...cycle, tempoBpm: tempo_bpm, ...key };
}

const noSuchScale = (scale: string, scales: readonly Listed[]) =>
  `INVALID_INPUT: there is no scale "${scale}". The scales are ${scales.map((each) => each.id).join(", ")}.`;

export function setProjectRequest(input: unknown, scales: readonly Listed[]): Checked<ProjectSettings> {
  const settings = settingsAsked(fieldsReadFor("set_project", input));
  if (!settings || !asksForAnySetting(settings)) return refusedQuoting(input, SET_PROJECT_NEEDS);
  if (settings.key !== null && !isKnown(settings.key.scale, scales)) return refused(noSuchScale(settings.key.scale, scales));
  return { request: settings };
}

export function changeTrackRequest(input: unknown, sounds: readonly Listed[]): Checked<TrackChange> {
  const { operation, ...fields } = fieldsReadFor("change_track", input);
  const change = changeFrom(TRACK_OPERATION_TABLE, operation, fields);
  if (!change) {
    return refusedQuoting(
      input,
      "INVALID_INPUT: change_track needs operation with what it acts on: add with sound (and name, or empty to have it named for its sound), " +
        "duplicate with track (and name, or empty to have it named after the original), " +
        "rename with track and name, delete with track, set_sound with track and sound, " +
        `or set_glide with track and amount (the glide time: a whole number of milliseconds from 0 to ${MOST_GLIDE_MS}).`,
    );
  }
  if ("sound" in change && !isKnown(change.sound, sounds)) {
    return refused(`INVALID_INPUT: there is no sound "${change.sound}". The sounds are ${idsWithNames(sounds)}.`);
  }
  return { request: change };
}

const isSwitchOrLeft = orNull(isBoolean);

const isVolume = (value: unknown): value is number => isWhole(value) && value >= 0 && value <= MOST_A_VOLUME_HOLDS;

const isVolumeOrLeft = orNull(isVolume);

export function mixTrackRequest(input: unknown): Checked<MixChange> {
  const { track, muted, soloed, volume } = fieldsReadFor("mix_track", input);
  if (!isName(track) || !isSwitchOrLeft(muted) || !isSwitchOrLeft(soloed) || !isVolumeOrLeft(volume) || noneAsked(muted, soloed, volume)) {
    return refusedQuoting(
      input,
      'INVALID_INPUT: mix_track needs track (its name) and at least one of muted ("on" or "off"), soloed ("on" ' +
        `or "off") and volume (a whole number from 0 to ${FULL_VOLUME}); "${UNCHANGED}" leaves a switch as it is, and ${LEAVE_VOLUME} the volume.`,
    );
  }
  return { request: { track, muted, soloed, volumePercent: volume } };
}

const isNameOrNone = orNull(isName);

function gridAsked(grid: unknown): number | null | Malformed {
  if (grid === null) return null;
  return isStepName(grid) ? STEP_TICKS[grid] : MALFORMED;
}

function clipAsked(atBar: unknown, endBar: unknown): ViewChange["select"] | Malformed {
  return isBarNumber(atBar) && endBar === null ? { clipAtBar: atBar } : MALFORMED;
}

const isNoneWord = (value: unknown): value is "none" => value === "none";

const isNoneOrLeft = orNull(isNoneWord);

function namedNotesAsked(lines: unknown, startBar: unknown, endBar: unknown): ViewChange["select"] | Malformed {
  return isText(lines) && !barsNamed(startBar, endBar) ? { namedNotes: lines } : MALFORMED;
}

function pitchesInBarsAsked(startBar: unknown, endBar: unknown, pitches: unknown): ViewChange["select"] | Malformed {
  const bars = barsOf(startBar, endBar);
  const named = pitches ?? EVERY_PITCH;
  return bars !== null && bars !== MALFORMED && isText(named) ? { ...bars, pitches: named } : MALFORMED;
}

interface SelectionFields {
  select: unknown;
  startBar: unknown;
  endBar: unknown;
  lines: unknown;
  pitches: unknown;
}

function selectionAsked({ select, startBar, endBar, lines, pitches }: SelectionFields): ViewChange["select"] | Malformed {
  if (select === "notes") return pitches === null ? namedNotesAsked(lines, startBar, endBar) : MALFORMED;
  if (lines !== null) return MALFORMED;
  if (select === "bars") return pitchesInBarsAsked(startBar, endBar, pitches);
  if (pitches !== null) return MALFORMED;
  if (select === "clip") return clipAsked(startBar, endBar);
  if (barsNamed(startBar, endBar)) return MALFORMED;
  return isNoneOrLeft(select) ? select : MALFORMED;
}

export const RECORD_INPUTS: readonly RecordInput[] = ["keys", "voice"];

const isRecordInput = (value: unknown): value is RecordInput => RECORD_INPUTS.some((input) => input === value);

const isRecordInputOrLeft = orNull(isRecordInput);

export function setViewRequest(input: unknown): Checked<ViewChange> {
  const { track, grid, show_start_bar, show_end_bar, select, select_start_bar, select_end_bar, select_notes, select_pitches, record_input, key_snap } = fieldsReadFor("set_view", input);
  const gridTicks = gridAsked(grid);
  const bars = barsOf(show_start_bar, show_end_bar);
  const selection = selectionAsked({ select, startBar: select_start_bar, endBar: select_end_bar, lines: select_notes, pitches: select_pitches });
  if (
    !isNameOrNone(track) ||
    gridTicks === MALFORMED ||
    bars === MALFORMED ||
    selection === MALFORMED ||
    !isRecordInputOrLeft(record_input) ||
    !isSwitchOrLeft(key_snap) ||
    noneAsked(track, gridTicks, bars, selection, record_input, key_snap)
  ) {
    return refusedQuoting(
      input,
      "INVALID_INPUT: set_view takes at least one of track (a track's name, or empty to leave it), grid " +
        `(${Object.keys(STEP_TICKS).join(", ")}, or "${UNCHANGED}"), show_start_bar with show_end_bar (whole numbers from 1 ` +
        `in order, or both 0), select ("${UNCHANGED}", "none", "bars" with select_start_bar and ` +
        `select_end_bar, and select_pitches naming the pitches or pads to keep to, separated by commas, or "" for every pitch; "clip" with select_start_bar alone; or "notes" with select_notes naming them, one per line; select_pitches is "" unless select is "bars"), record_input ("keys", "voice", or "${UNCHANGED}"), and ` +
        `key_snap ("on", "off", or "${UNCHANGED}").`,
    );
  }
  return { request: { ...NO_VIEW_CHANGE, track, gridTicks, bars, select: selection, recordInput: record_input, keySnap: key_snap } };
}

export function setNotesBehindRequest(input: unknown): Checked<ViewChange> {
  const { all, track, on_others, others_here } = fieldsReadFor("set_notes_behind", input);
  const forATrack = !noneAsked(on_others, others_here);
  if (
    !isSwitchOrLeft(all) ||
    !isSwitchOrLeft(on_others) ||
    !isSwitchOrLeft(others_here) ||
    !isTrackIfNeeded(track, forATrack) ||
    noneAsked(all, on_others, others_here)
  ) {
    return refusedQuoting(
      input,
      'INVALID_INPUT: set_notes_behind needs at least one of all ("on" or "off"), or track (its name) with ' +
        `on_others and others_here ("on", "off", or "${UNCHANGED}" to leave one).`,
    );
  }
  return { request: { ...NO_VIEW_CHANGE, behindAll: all, behindTrack: track, onOthers: on_others, othersHere: others_here } };
}

export const SET_ASIDE_OPERATIONS = ["list", "bring_back"] as const;

export type SetAsideRequest = { readonly operation: "list" } | { readonly operation: "bring_back"; readonly proposal: number };

function setAsideAsked(operation: unknown, proposal: unknown): SetAsideRequest | null {
  if (operation === "list" && proposal === null) return { operation };
  return operation === "bring_back" && isProposalNumber(proposal) ? { operation, proposal } : null;
}

export function setAsideProposalsRequest(input: unknown): Checked<SetAsideRequest> {
  const { operation, proposal } = fieldsReadFor("set_aside_proposals", input);
  const asked = setAsideAsked(operation, proposal);
  if (!asked) {
    return refusedQuoting(
      input,
      'INVALID_INPUT: set_aside_proposals needs operation "list" with proposal 0, or "bring_back" with proposal ' +
        `(the number "list" gives, a whole number from 1).`,
    );
  }
  return { request: asked };
}

export interface VariationPick {
  readonly track: string;
  readonly variation: string;
}

export function pickVariationRequest(input: unknown): Checked<VariationPick> {
  const { track, variation } = fieldsReadFor("pick_variation", input);
  if (!isNameOrNone(track) || !isName(variation)) {
    return refusedQuoting(
      input,
      "INVALID_INPUT: pick_variation needs variation (the label of one of the open proposal's variations) and track " +
        `(the name of a track the proposal changes, or "" to pick it for every track).`,
    );
  }
  return { request: { track: track ?? "", variation: variation.trim() } };
}
