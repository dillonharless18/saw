import type { BarsCopy, MixChange, NoteRef, NotesTransform, NotesWrite, NoteTransform, ProjectSettings, TrackChange } from "../bridge";
import { NOTE_NAMES } from "../pianoRoll/noteText";
import { NO_VIEW_CHANGE, type Bars, type ViewChange } from "../viewChange";
import { changeFrom, operationsChecking, type Operation } from "./operationFields";

export type Checked<Request> = { readonly request: Request } | { readonly refusal: string };

const refused = (refusal: string) => ({ refusal });

export type Joining<Request> = Omit<Request, "into"> & { readonly extend: boolean };

/** Highest bar number the core's 32-bit bar count can take. */
const MAX_BAR = 0xffff_ffff;

// No field of any tool is "a type or null". Anthropic's API compiles the
// schemas of every strict tool in a request together and refuses more than
// 16 fields that can be of more than one type (its structured-outputs page,
// read 2026-11-23), and these tools had 28. So a field says "not in use" or
// "leave this alone" with a plain value of its own type: `NOT_IN_USE` for a
// number, an empty text for a name, a word for a switch (`SWITCH`). The
// tools still take null where they did, so a model that sends one is not
// refused.

/**
 * What a number field holds when it is not in use. No bar, velocity or
 * tempo is 0, and where a count or a number of semitones could be, 0 of it
 * would do nothing and is refused anyway.
 */
const NOT_IN_USE = 0;
/** What a volume field holds to leave the volume as it is (0 being silence). */
export const LEAVE_VOLUME = -1;
/**
 * What a field of words says to leave a thing as it is: the key, the Grid,
 * the selection, a switch. A word, since Anthropic's API refuses a list of
 * choices (`enum`) on a field that may also be null.
 */
export const UNCHANGED = "unchanged";
/** What an on/off field holds: on, off, or left as it is. */
export const SWITCH = ["on", "off", UNCHANGED] as const;

/**
 * A tool's input with null wherever a field is not in use, which is how
 * the checks below know it. `notInUse` names each such number or text
 * field with the value that says so (blank text counts, for ""), and
 * `switches` the on/off fields, whose words become true, false or null.
 */
function inUse(input: unknown, notInUse: Record<string, number | string>, switches: readonly string[] = []): Record<string, unknown> {
  const fields = { ...((input ?? {}) as Record<string, unknown>) };
  for (const [name, unused] of Object.entries(notInUse)) {
    if (saysNotInUse(fields[name], unused)) fields[name] = null;
  }
  for (const name of switches) {
    const word = fields[name];
    if (isSwitchWord(word)) fields[name] = SWITCH_SAYS[word];
  }
  return fields;
}

const isBlank = (value: unknown) => typeof value === "string" && value.trim() === "";

const saysNotInUse = (value: unknown, unused: number | string) => value === unused || (unused === "" && isBlank(value));

const SWITCH_SAYS: Readonly<Record<(typeof SWITCH)[number], boolean | null>> = { on: true, off: false, [UNCHANGED]: null };

const isSwitchWord = (value: unknown): value is (typeof SWITCH)[number] => typeof value === "string" && Object.hasOwn(SWITCH_SAYS, value);

/** A whole number. */
const isWhole = (value: unknown): value is number => typeof value === "number" && Number.isInteger(value);

export const isBarNumber = (value: unknown): value is number => isWhole(value) && value >= 1 && value <= MAX_BAR;

/** The steps notes can be quantised to, by name, in ticks (960 to a quarter note): the Grid menu's. */
export const STEPS: Record<string, number> = { "1/4": 960, "1/8": 480, "1/16": 240, "1/32": 120 };
/** What `step` says when the operation is not a quantise. A word: see `UNCHANGED`. */
export const NO_STEP = "none";
/** The quietest and loudest a note can be made. */
export const MIN_VELOCITY = 1;
export const MAX_VELOCITY = 127;

/** The furthest a transpose can go: from the lowest note there is to the highest. */
const MAX_SEMITONES = 127;
/** The most velocities, and lengths, can be scaled by: enough to take the softest note to the hardest. */
const MAX_PERCENT = 12_700;

export const OPERATIONS = [
  "transpose",
  "quantise",
  "set_velocity",
  "scale_velocity",
  "move",
  "set_length",
  "change_length",
  "scale_length",
  "shift_pad",
] as const;
/** The most steps notes can be moved, or be long, in one call: about a 999-bar project of 4/4 in 1/32s. */
export const MAX_STEPS = 32_000;

const isStepName = (value: unknown): value is string => typeof value === "string" && Object.hasOwn(STEPS, value);

const transformOperation = operationsChecking({ semitones: isWhole, step: isStepName, count: isWhole, velocity: isWhole, percent: isWhole });

interface TransformOperation extends Operation<NoteTransform> {
  readonly values: string;
}

const isCountEitherWay = ({ count }: { count: number }) => count !== 0 && Math.abs(count) <= MAX_STEPS;
const isPercent = ({ percent }: { percent: number }) => percent > 0 && percent <= MAX_PERCENT;
const PERCENT_VALUES = "a whole number above 0";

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
    ...transformOperation({ step: "needed" }, ({ step }) => ({ type: "quantise", stepTicks: STEPS[step] })),
    values: Object.keys(STEPS).join(", "),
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
  move: {
    ...transformOperation({ step: "needed", count: "needed" }, ({ step, count }) => ({ type: "move", ticks: count * STEPS[step] }), isCountEitherWay),
    values: "a whole number, not 0, negative for earlier",
  },
  set_length: {
    ...transformOperation(
      { step: "needed", count: "needed" },
      ({ step, count }) => ({ type: "setLength", ticks: count * STEPS[step] }),
      ({ count }) => count >= 1 && count <= MAX_STEPS,
    ),
    values: "a whole number from 1",
  },
  change_length: {
    ...transformOperation(
      { step: "needed", count: "needed" },
      ({ step, count }) => ({ type: "changeLength", ticks: count * STEPS[step] }),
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

/** The most bars a project can have, and its tempo range, as in the core (said in the tool's description). */
export const MAX_BARS = 999;
export const MIN_TEMPO = 20;
export const MAX_TEMPO = 300;

const isNumber = (value: unknown): value is number => typeof value === "number" && Number.isFinite(value);

/** What `key_root` says to take the project out of its key. */
export const NO_KEY = "none";

/** What `change_track` can do to the tracks, one at a call. */
export const TRACK_OPERATIONS = ["add", "duplicate", "rename", "delete", "set_sound"] as const;
/** What `sound` says when the operation is not one that names a sound. A word: see `UNCHANGED`. */
export const NO_SOUND = "none";

/** Text with something in it. */
const isName = (value: unknown): value is string => typeof value === "string" && value.trim() !== "";

const trackOperation = operationsChecking({ track: isName, name: isName, sound: isName });

const trimmed = (name: string | null) => (name === null ? null : name.trim());

const TRACK_OPERATION_TABLE: Record<(typeof TRACK_OPERATIONS)[number], Operation<TrackChange>> = {
  add: trackOperation({ name: "optional", sound: "needed" }, ({ name, sound }) => ({ type: "add", name: trimmed(name), sound })),
  duplicate: trackOperation({ track: "needed", name: "optional" }, ({ track, name }) => ({ type: "duplicate", track, name: trimmed(name) })),
  rename: trackOperation({ track: "needed", name: "needed" }, ({ track, name }) => ({ type: "rename", track, name: name.trim() })),
  delete: trackOperation({ track: "needed" }, ({ track }) => ({ type: "delete", track })),
  set_sound: trackOperation({ track: "needed", sound: "needed" }, ({ track, sound }) => ({ type: "setSound", track, sound })),
};

/** The top of a track's fader, as a percentage: where it plays as written. */
export const FULL_VOLUME = 100;
/** The largest number the core's volume field can carry; anything over `FULL_VOLUME` it refuses, with a reason. */
const MOST_A_VOLUME_HOLDS = 255;

/** The range of bars two inputs give, if they are two bar numbers in order; null if both are null. */
const MALFORMED = "malformed";

type Malformed = typeof MALFORMED;

function barsOf(startBar: unknown, endBar: unknown): Bars | null | Malformed {
  if (startBar === null && endBar === null) return null;
  return isBarNumber(startBar) && isBarNumber(endBar) && startBar <= endBar ? { startBar, endBar } : MALFORMED;
}

const fieldsOf = (input: unknown) => (input ?? {}) as Record<string, unknown>;

export function readRegionRequest(input: unknown): Checked<Bars> {
  const { start_bar, end_bar } = fieldsOf(input);
  if (!isBarNumber(start_bar) || !isBarNumber(end_bar)) {
    return refused(`INVALID_INPUT: start_bar and end_bar must be whole numbers from 1, got ${JSON.stringify(input)}`);
  }
  return { request: { startBar: start_bar, endBar: end_bar } };
}

const isLabelOrNone = (value: unknown): value is string | null => value === null || typeof value === "string";

export function writeNotesRequest(input: unknown): Checked<Joining<NotesWrite>> {
  const { track, start_bar, end_bar, notes, variation = null, extend = false } = inUse(input, { variation: "" });
  if (
    typeof track !== "string" ||
    typeof notes !== "string" ||
    !isBarNumber(start_bar) ||
    !isBarNumber(end_bar) ||
    !isLabelOrNone(variation) ||
    typeof extend !== "boolean"
  ) {
    return refused(
      "INVALID_INPUT: write_notes needs track (text), start_bar and end_bar (whole numbers from 1), " +
        "notes (text, one note per line), variation (a short label, or empty for none) and extend (true or false). " +
        `Got ${JSON.stringify(input)}`,
    );
  }
  return { request: { track, startBar: start_bar, endBar: end_bar, notes, variation: trimmed(variation), extend } };
}

const isTimes = (value: unknown): value is number => isWhole(value) && value >= 1 && value <= MAX_BARS;

const isTrackIfNeeded = (track: unknown, needed: boolean): track is string | null => (needed ? isName(track) : track === null);

export function copyBarsRequest(input: unknown): Checked<Joining<BarsCopy>> {
  const {
    track = null,
    every_track = false,
    from_start_bar,
    from_end_bar,
    to_start_bar,
    times,
    variation = null,
    extend = false,
  } = inUse(input, { track: "", variation: "" });
  if (
    typeof every_track !== "boolean" ||
    !isTrackIfNeeded(track, !every_track) ||
    !isBarNumber(from_start_bar) ||
    !isBarNumber(from_end_bar) ||
    !isBarNumber(to_start_bar) ||
    !isTimes(times) ||
    !isLabelOrNone(variation) ||
    typeof extend !== "boolean"
  ) {
    return refused(
      'INVALID_INPUT: copy_bars needs track (its name) with every_track false, or track "" with every_track true; from_start_bar, from_end_bar ' +
        `and to_start_bar (whole numbers from 1), times (a whole number from 1 to ${MAX_BARS}), variation (a ` +
        `label, or empty for none) and extend (true or false). Got ${JSON.stringify(input)}`,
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
  if (target === "bars" && typeof track === "string" && isBarNumber(startBar) && isBarNumber(endBar)) return { track, startBar, endBar };
  return null;
}

export function transformNotesRequest(input: unknown, selected: readonly NoteRef[]): Checked<NotesTransform> {
  const {
    target,
    track = null,
    start_bar = null,
    end_bar = null,
    operation,
    ...fields
  } = inUse(input, { track: "", start_bar: NOT_IN_USE, end_bar: NOT_IN_USE, semitones: NOT_IN_USE, count: NOT_IN_USE, velocity: NOT_IN_USE, percent: NOT_IN_USE });
  const transform = changeFrom(TRANSFORM_OPERATION_TABLE, operation, fields);
  const targeted = notesTargeted(target, track, start_bar, end_bar);
  if (!transform || !targeted) {
    return refused(
      'INVALID_INPUT: transform_notes needs target ("selection", or "bars" with track, start_bar and end_bar), ' +
        `and operation with its own value: ${OPERATIONS_SAID}; count is at most ${MAX_STEPS} either way. ` +
        `Got ${JSON.stringify(input)}`,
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

export const leftAsItIs = (value: unknown) => value === UNCHANGED || value === null;

const isBarOrNone = (value: unknown): value is number | null => value === null || isBarNumber(value);

const isTempoOrNone = (value: unknown): value is number | null => value === null || isNumber(value);

const isKnown = (id: string, ids: readonly string[]) => ids.length === 0 || ids.includes(id);

type LoopAsked = Pick<ProjectSettings, "loopStartBar" | "loopEndBar">;

const LOOP_LEFT: LoopAsked = { loopStartBar: null, loopEndBar: null };

function loopAsked(startBar: unknown, endBar: unknown): LoopAsked | null {
  if (startBar === null && endBar === null) return LOOP_LEFT;
  return isBarNumber(startBar) && isBarNumber(endBar) ? { loopStartBar: startBar, loopEndBar: endBar } : null;
}

type KeyAsked = Pick<ProjectSettings, "key" | "clearKey">;

const KEY_LEFT: KeyAsked = { key: null, clearKey: false };

const KEY_CLEARED: KeyAsked = { key: null, clearKey: true };

function keyAsked(root: unknown, scale: unknown): KeyAsked | null {
  if (leftAsItIs(root) && leftAsItIs(scale)) return KEY_LEFT;
  if (root === NO_KEY && leftAsItIs(scale)) return KEY_CLEARED;
  const note = typeof root === "string" ? NOTE_NAMES.indexOf(root) : -1;
  if (note >= 0 && typeof scale === "string" && scale !== UNCHANGED) return { key: { root: note, scale }, clearKey: false };
  return null;
}

const asksForAnySetting = ({ lengthBars, loopStartBar, tempoBpm, key, clearKey }: ProjectSettings) =>
  lengthBars !== null || loopStartBar !== null || tempoBpm !== null || key !== null || clearKey;

const setProjectNeeds = (input: unknown) =>
  "INVALID_INPUT: set_project needs at least one of length_bars (a whole number from 1), " +
  "loop_start_bar with loop_end_bar (whole numbers from 1, both or neither), tempo_bpm (a number) and " +
  `the key (key_root, one of ${NOTE_NAMES.join(" ")}, with key_scale; or key_root "${NO_KEY}" with ` +
  `key_scale "${UNCHANGED}"); 0 leaves a setting alone, and "${UNCHANGED}" leaves the key alone. ` +
  `Got ${JSON.stringify(input)}`;

export function setProjectRequest(input: unknown, scaleIds: readonly string[]): Checked<ProjectSettings> {
  const {
    length_bars = null,
    loop_start_bar = null,
    loop_end_bar = null,
    tempo_bpm = null,
    key_root = UNCHANGED,
    key_scale = UNCHANGED,
  } = inUse(input, { length_bars: NOT_IN_USE, loop_start_bar: NOT_IN_USE, loop_end_bar: NOT_IN_USE, tempo_bpm: NOT_IN_USE });
  const loop = loopAsked(loop_start_bar, loop_end_bar);
  const key = keyAsked(key_root, key_scale);
  if (!isBarOrNone(length_bars) || !isTempoOrNone(tempo_bpm) || !loop || !key) return refused(setProjectNeeds(input));
  const settings: ProjectSettings = { lengthBars: length_bars, ...loop, tempoBpm: tempo_bpm, ...key };
  if (!asksForAnySetting(settings)) return refused(setProjectNeeds(input));
  if (settings.key !== null && !isKnown(settings.key.scale, scaleIds)) {
    return refused(`INVALID_INPUT: there is no scale "${settings.key.scale}". The scales are ${scaleIds.join(", ")}.`);
  }
  return { request: settings };
}

interface Listed {
  readonly id: string;
  readonly name: string;
}

export const idsWithNames = (items: readonly Listed[]) =>
  items.map((item) => `${item.id} (${item.name})`).join(", ");

export function changeTrackRequest(input: unknown, sounds: readonly Listed[]): Checked<TrackChange> {
  const { operation, ...fields } = inUse(input, { track: "", name: "", sound: NO_SOUND });
  const change = changeFrom(TRACK_OPERATION_TABLE, operation, fields);
  if (!change) {
    return refused(
      "INVALID_INPUT: change_track needs operation with what it acts on: add with sound (and name, or empty to have it named for its sound), " +
        "duplicate with track (and name, or empty to have it named after the original), " +
        "rename with track and name, delete with track, or set_sound with track and sound. " +
        `Got ${JSON.stringify(input)}`,
    );
  }
  if ("sound" in change && !isKnown(change.sound, sounds.map((sound) => sound.id))) {
    return refused(`INVALID_INPUT: there is no sound "${change.sound}". The sounds are ${idsWithNames(sounds)}.`);
  }
  return { request: change };
}

const isSwitchOrLeft = (value: unknown): value is boolean | null => value === null || typeof value === "boolean";

const isVolumeOrLeft = (value: unknown): value is number | null =>
  value === null || (isWhole(value) && value >= 0 && value <= MOST_A_VOLUME_HOLDS);

const noneAsked = (...values: unknown[]) => values.every((value) => value === null);

export function mixTrackRequest(input: unknown): Checked<MixChange> {
  const { track, muted = null, soloed = null, volume = null } = inUse(input, { volume: LEAVE_VOLUME }, ["muted", "soloed"]);
  if (!isName(track) || !isSwitchOrLeft(muted) || !isSwitchOrLeft(soloed) || !isVolumeOrLeft(volume) || noneAsked(muted, soloed, volume)) {
    return refused(
      'INVALID_INPUT: mix_track needs track (its name) and at least one of muted ("on" or "off"), soloed ("on" ' +
        `or "off") and volume (a whole number from 0 to ${FULL_VOLUME}); "${UNCHANGED}" leaves a switch as it is, and ${LEAVE_VOLUME} the volume. ` +
        `Got ${JSON.stringify(input)}`,
    );
  }
  return { request: { track, muted, soloed, volumePercent: volume } };
}

const isNameOrNone = (value: unknown): value is string | null => value === null || isName(value);

function gridAsked(grid: unknown): number | null | Malformed {
  if (leftAsItIs(grid)) return null;
  return isStepName(grid) ? STEPS[grid] : MALFORMED;
}

function selectionAsked(select: unknown, picked: Bars | null | Malformed): ViewChange["select"] | Malformed {
  if (select === "bars") return picked ?? MALFORMED;
  if (picked !== null) return MALFORMED;
  if (select === "none") return "none";
  return leftAsItIs(select) ? null : MALFORMED;
}

export function setViewRequest(input: unknown): Checked<ViewChange> {
  const {
    track = null,
    grid = UNCHANGED,
    show_start_bar = null,
    show_end_bar = null,
    select = UNCHANGED,
    select_start_bar = null,
    select_end_bar = null,
  } = inUse(input, { track: "", show_start_bar: NOT_IN_USE, show_end_bar: NOT_IN_USE, select_start_bar: NOT_IN_USE, select_end_bar: NOT_IN_USE });
  const gridTicks = gridAsked(grid);
  const bars = barsOf(show_start_bar, show_end_bar);
  const selection = selectionAsked(select, barsOf(select_start_bar, select_end_bar));
  if (
    !isNameOrNone(track) ||
    gridTicks === MALFORMED ||
    bars === MALFORMED ||
    selection === MALFORMED ||
    noneAsked(track, gridTicks, bars, selection)
  ) {
    return refused(
      "INVALID_INPUT: set_view takes at least one of track (a track's name, or empty to leave it), grid " +
        `(${Object.keys(STEPS).join(", ")}, or "${UNCHANGED}"), show_start_bar with show_end_bar (whole numbers from 1 ` +
        `in order, or both 0), and select ("${UNCHANGED}", "none", or "bars" with select_start_bar and ` +
        `select_end_bar). Got ${JSON.stringify(input)}`,
    );
  }
  return { request: { ...NO_VIEW_CHANGE, track, gridTicks, bars, select: selection } };
}

export function setNotesBehindRequest(input: unknown): Checked<ViewChange> {
  const { all = null, track = null, on_others = null, others_here = null } = inUse(input, { track: "" }, ["all", "on_others", "others_here"]);
  const forATrack = !noneAsked(on_others, others_here);
  if (
    !isSwitchOrLeft(all) ||
    !isSwitchOrLeft(on_others) ||
    !isSwitchOrLeft(others_here) ||
    !isTrackIfNeeded(track, forATrack) ||
    noneAsked(all, on_others, others_here)
  ) {
    return refused(
      'INVALID_INPUT: set_notes_behind needs at least one of all ("on" or "off"), or track (its name) with ' +
        `on_others and others_here ("on", "off", or "${UNCHANGED}" to leave one). Got ${JSON.stringify(input)}`,
    );
  }
  return { request: { ...NO_VIEW_CHANGE, behindAll: all, behindTrack: track, onOthers: on_others, othersHere: others_here } };
}
