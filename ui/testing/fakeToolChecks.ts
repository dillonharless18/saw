import { CURVE_SETTINGS, type PointAsked, type ClipChange, type CurveSetting, type MixChange, type NoteTransform, type ProjectSettings, type RecordInput, type TimeSignature, type TrackChange } from "../bridge";
import { MOST_SENT } from "../sendAmount";
import {
  type Checked,
  eachReadFor,
  everyListedOperation,
  FULL_VOLUME,
  idsWithNames,
  LEAVE_VOLUME,
  type Listed,
  MAX_BARS,
  MAX_STEPS,
  MAX_VELOCITY,
  MAX_VELOCITY_CHANGE,
  MIN_VELOCITY,
  MOST_GLIDE_MS,
  NO_KEY,
  OPERATIONS,
  RECORD_INPUTS,
  type SetAsideRequest,
  STEP_TICKS,
  SUMMARY_EXAMPLE,
  type ToolName,
  type ToolRequests,
  UNCHANGED,
} from "../model/toolRequests";
import { changeFrom, operationsChecking, type Operation } from "./operationFields";
import { NOTE_NAMES } from "../pianoRoll/noteText";
import { OFFERED_TIME_SIGNATURES } from "../model/timeSignatures";
import { SWING_RANGE_WORDS, SWING_STEPS_WORDS } from "../pianoRoll/swing";
import { HARD_SIDE } from "../pan";
import { REPLACE, SELECT_HOWS, type Bars, type LayoutAction, type SelectHow, type ViewChange } from "../viewChange";
import { SOUNDS } from "./fakeSounds";
import { CLICK_RANGES } from "../settings/click";
import { isTheme } from "../settings/theme";
import { isToolbarItem, TOOLBAR_ITEMS, type ToolbarHidden } from "../toolbar/toolbarItems";
import { STRIP_ENTRIES, type StripEntryId } from "../strip/stripEntries";
import { PANE_LIMITS, type Pane } from "../paneSizes";

type Fields = Readonly<Record<string, unknown>>;

const SCALES_THE_CORE_HAS: readonly Listed[] = [
  "major",
  "minor",
  "dorian",
  "phrygian",
  "lydian",
  "mixolydian",
  "locrian",
  "major-pentatonic",
  "minor-pentatonic",
].map((id) => ({ id, name: id }));

const soundsTheCoreHas = (): readonly Listed[] => [...SOUNDS, { id: "audio", name: "an audio track, which holds no notes" }];

const refused = (refusal: string) => ({ refusal });

const refusedQuoting = (said: string, needs: string) => refused(`${needs} Got ${said}`);

const MOST_A_BAR_NUMBER_HOLDS = 0xffff_ffff;
const MOST_A_BEAT_NUMBER_HOLDS = 0xffff_ffff;
const MOST_A_PROPOSAL_NUMBER_HOLDS = 0xffff_ffff;

const isText = (value: unknown): value is string => typeof value === "string";

const isBoolean = (value: unknown): value is boolean => typeof value === "boolean";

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

const EVERY_PITCH = "";

const MAX_SEMITONES = 127;
const MAX_PERCENT = MAX_VELOCITY * 100;

const isStepName = (value: unknown): value is string => isText(value) && Object.hasOwn(STEP_TICKS, value);

const transformOperation = operationsChecking({ semitones: isWhole, step: isStepName, count: isWhole, velocity: isWhole, percent: isWhole });

interface TransformOperation extends Operation<NoteTransform> {
  readonly values: string;
}

const isCountEitherWay = ({ count }: { count: number }) => count !== 0 && Math.abs(count) <= MAX_STEPS;
const isPercent = ({ percent }: { percent: number }) => percent > 0 && percent <= MAX_PERCENT;
const PERCENT_VALUES = "a whole number above 0";
const STEP_NAMES = Object.keys(STEP_TICKS).join(", ");

export const TRANSFORM_OPERATION_TABLE = everyListedOperation<Readonly<Record<string, TransformOperation>>>("the fake core's", "transform_notes", {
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
  swing: {
    ...transformOperation(
      { step: "needed", percent: "needed" },
      ({ step, percent }) => ({ type: "swing", stepTicks: STEP_TICKS[step], percent }),
      ({ percent }) => percent >= 0 && percent <= MAX_PERCENT,
    ),
    values: `step ${SWING_STEPS_WORDS}, percent a whole number from ${SWING_RANGE_WORDS}`,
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
});

const saidAsList = (items: readonly string[]) => `${items.slice(0, -1).join(", ")}, or ${items[items.length - 1]}`;

const OPERATIONS_SAID = saidAsList(
  OPERATIONS.map((operation) => {
    const { fields, values } = TRANSFORM_OPERATION_TABLE[operation];
    return `${operation} with ${fields.join(" and ")} (${values})`;
  }),
);

const isNumber = (value: unknown): value is number => typeof value === "number" && Number.isFinite(value);

const isName = (value: unknown): value is string => isText(value) && value.trim() !== "";

const isGlideMs = (ms: number) => ms >= 0 && ms <= MOST_GLIDE_MS;

const isPan = (pan: number) => pan >= -HARD_SIDE && pan <= HARD_SIDE;


const isCurveSetting = (value: unknown): value is CurveSetting => CURVE_SETTINGS.includes(value as CurveSetting);

const isBendOrNone = (bend: unknown) => bend === undefined || bend === null || isWhole(bend);

const isPointAsked = (value: unknown): value is PointAsked =>
  typeof value === "object" &&
  value !== null &&
  isText((value as PointAsked).at) &&
  (isWhole((value as PointAsked).value) || isText((value as PointAsked).value)) &&
  isBendOrNone((value as PointAsked).bend);

const pointsRead = (points: readonly PointAsked[]): PointAsked[] => points.map(({ at, value, bend }) => ({ at, value, bend: bend ?? 0 }));

const arePointsAsked = (value: unknown): value is PointAsked[] => Array.isArray(value) && value.every(isPointAsked);

const trackOperation = operationsChecking({
  track: isName,
  name: isName,
  sound: isName,
  amount: isWhole,
  setting: isCurveSetting,
  points: arePointsAsked,
  plugin: isName,
  sound_settings: isName,
  controls: isName,
});

const curveOperation = (type: "setCurve" | "changePoint") =>
  trackOperation(
    { track: "optional", setting: "needed", name: "optional", amount: "optional", points: "needed" },
    ({ track, setting, name, amount, points }) => ({
      type,
      track: track ?? "",
      setting,
      to: setting === "send" || setting === "control" ? (name ?? "") : "",
      place: setting === "control" ? (amount ?? 0) : 0,
      points: pointsRead(points),
    }),
    ({ setting, name, amount }) => (setting !== "send" || name !== null) && (setting !== "control" || (name !== null && amount !== null && amount >= 0)),
  );

const effectSwitched = (on: boolean) =>
  trackOperation(
    { track: "optional", amount: "needed" },
    ({ track, amount }) => ({ type: "switchEffect" as const, track: track ?? "", place: amount - 1, on }),
    ({ amount }) => amount >= 1,
  );

const trimmed = (name: string | null) => (name === null ? null : name.trim());

const NAMED_FIELDS = new Set(["track", "sound", "name", "to_track", "layout"]);

const withNamesTrimmed = (fields: Fields): Fields =>
  Object.fromEntries(Object.entries(fields).map(([field, value]) => [field, NAMED_FIELDS.has(field) && isText(value) ? value.trim() : value]));

const TRACK_OPERATION_TABLE = everyListedOperation<Readonly<Record<string, Operation<TrackChange>>>>("the fake core's", "change_track", {
  add: trackOperation({ name: "optional", sound: "needed" }, ({ name, sound }) => ({ type: "add", name, sound })),
  duplicate: trackOperation({ track: "needed", name: "optional" }, ({ track, name }) => ({ type: "duplicate", track, name })),
  rename: trackOperation({ track: "needed", name: "needed" }, ({ track, name }) => ({ type: "rename", track, name })),
  delete: trackOperation({ track: "needed" }, ({ track }) => ({ type: "delete", track })),
  move: trackOperation(
    { track: "needed", amount: "needed" },
    ({ track, amount }) => ({ type: "move", track, place: amount - 1 }),
    ({ amount }) => amount >= 1,
  ),
  set_sound: trackOperation({ track: "needed", sound: "needed" }, ({ track, sound }) => ({ type: "setSound", track, sound })),
  set_glide: trackOperation(
    { track: "needed", amount: "needed" },
    ({ track, amount }) => ({ type: "setGlide", track, ms: amount }),
    ({ amount }) => isGlideMs(amount),
  ),
  set_pan: trackOperation(
    { track: "needed", amount: "needed" },
    ({ track, amount }) => ({ type: "setPan", track, pan: amount }),
    ({ amount }) => isPan(amount),
  ),
  set_curve: curveOperation("setCurve"),
  change_point: curveOperation("changePoint"),
  set_plugin: trackOperation({ track: "needed", plugin: "needed" }, ({ track, plugin }) => ({ type: "setPlugin", track, plugin })),
  clear_plugin: trackOperation({ track: "needed" }, ({ track }) => ({ type: "clearPlugin", track })),
  add_effect: trackOperation({ track: "optional", plugin: "needed" }, ({ track, plugin }) => ({ type: "addEffect", track: track ?? "", plugin })),
  remove_effect: trackOperation(
    { track: "optional", amount: "needed" },
    ({ track, amount }) => ({ type: "removeEffect", track: track ?? "", place: amount - 1 }),
    ({ amount }) => amount >= 1,
  ),
  move_effect: trackOperation(
    { track: "optional", amount: "needed", name: "optional" },
    ({ track, amount, name }) => ({ type: "moveEffect", track: track ?? "", place: amount - 1, to: name ?? "" }),
    ({ amount }) => amount >= 1,
  ),
  effect_off: effectSwitched(false),
  effect_on: effectSwitched(true),
  set_sound_settings: trackOperation({ track: "needed", sound_settings: "needed" }, ({ track, sound_settings }) => ({
    type: "setSoundSettings",
    track,
    settings: sound_settings,
  })),
  set_plugin_controls: trackOperation(
    { track: "optional", amount: "needed", controls: "needed" },
    ({ track, amount, controls }) => ({ type: "setPluginControls", track: track ?? "", place: amount, controls }),
    ({ amount }) => amount >= 0,
  ),
  add_bus: trackOperation({ name: "optional" }, ({ name }) => ({ type: "addBus", name })),
  rename_bus: trackOperation({ track: "needed", name: "needed" }, ({ track, name }) => ({ type: "renameBus", bus: track, name })),
  delete_bus: trackOperation({ track: "needed" }, ({ track }) => ({ type: "deleteBus", bus: track })),
  route: trackOperation({ track: "needed", name: "optional" }, ({ track, name }) => ({ type: "route", track, to: name ?? "" })),
  set_send: trackOperation(
    { track: "needed", name: "needed", amount: "needed" },
    ({ track, name, amount }) => ({ type: "setSend", track, to: name, amount }),
    ({ amount }) => amount >= 0 && amount <= MOST_SENT,
  ),
  remove_send: trackOperation({ track: "needed", name: "needed" }, ({ track, name }) => ({ type: "removeSend", track, to: name })),
});

const clipOperation = operationsChecking({
  track: isName,
  bar: isBarNumber,
  name: isName,
  to_bar: isBarNumber,
  start_bar: isBarNumber,
  end_bar: isBarNumber,
  to_track: isName,
  seconds: (value: unknown): value is number => isNumber(value) && value >= 0,
});

const CLIP_OPERATION_TABLE = everyListedOperation<Readonly<Record<string, Operation<ClipChange>>>>("the fake core's", "change_clip", {
  split: clipOperation({ track: "needed", bar: "needed" }, ({ track, bar }) => ({ type: "split", track, bar })),
  rename: clipOperation({ track: "needed", bar: "needed", name: "needed" }, ({ track, bar, name }) => ({ type: "rename", track, bar, name })),
  delete: clipOperation({ track: "needed", bar: "needed" }, ({ track, bar }) => ({ type: "delete", track, bar })),
  move: clipOperation({ track: "needed", bar: "needed", to_bar: "needed", to_track: "optional" }, ({ track, bar, to_bar, to_track }) => ({
    type: "move",
    track,
    bar,
    toBar: to_bar,
    toTrack: to_track,
  })),
  duplicate: clipOperation({ track: "needed", bar: "needed", to_bar: "optional", to_track: "optional" }, ({ track, bar, to_bar, to_track }) => ({
    type: "duplicate",
    track,
    bar,
    toBar: to_bar,
    toTrack: to_track,
  })),
  resize: clipOperation(
    { track: "needed", bar: "needed", start_bar: "optional", end_bar: "optional" },
    ({ track, bar, start_bar, end_bar }) => ({ type: "resize", track, bar, startBar: start_bar, endBar: end_bar }),
  ),
  loop: clipOperation({ track: "needed", bar: "needed", end_bar: "needed" }, ({ track, bar, end_bar }) => ({ type: "loop", track, bar, endBar: end_bar })),
  unloop: clipOperation({ track: "needed", bar: "needed" }, ({ track, bar }) => ({ type: "unloop", track, bar })),
  create: clipOperation(
    { track: "needed", start_bar: "needed", end_bar: "needed", name: "optional" },
    ({ track, start_bar, end_bar, name }) => ({ type: "create", track, startBar: start_bar, endBar: end_bar, name: name ?? "" }),
    ({ start_bar, end_bar }) => end_bar >= start_bar,
  ),
  import: clipOperation({ track: "optional", bar: "needed" }, ({ track, bar }) => ({ type: "import", track, bar })),
  fade_in: clipOperation({ track: "needed", bar: "needed", seconds: "needed" }, ({ track, bar, seconds }) => ({ type: "fade", track, bar, end: "in", seconds })),
  fade_out: clipOperation({ track: "needed", bar: "needed", seconds: "needed" }, ({ track, bar, seconds }) => ({ type: "fade", track, bar, end: "out", seconds })),
  crossfade: clipOperation({ track: "needed", bar: "needed", seconds: "needed" }, ({ track, bar, seconds }) => ({ type: "crossfade", track, bar, seconds })),
});

function changeClip(fields: Fields, said: string): Checked<ClipChange> {
  const { operation, ...rest } = fields;
  const change = changeFrom(CLIP_OPERATION_TABLE, operation, withNamesTrimmed(rest));
  if (!change) {
    return refusedQuoting(
      said,
      "INVALID_INPUT: change_clip needs operation with what it acts on: split with track (its name) and bar " +
        "(a whole number from 1, the bar the second part starts at), rename with track, bar (any bar the clip plays) " +
        `and name (not empty), delete with track and bar (any bar the clip plays), move with track, bar (any bar the clip ` +
        `plays), to_bar (a whole number from 1, the bar its first bar moves to) and to_track (the track it moves to, or "" for its own), duplicate with track, bar (any bar the ` +
        `clip plays), to_bar (the copy's first bar, or 0 for straight after the clip, or for the same bars on another track) and to_track (the track it is copied to, or "" for its own), resize with track, bar (any bar ` +
        `the clip plays), start_bar (its new first bar, or 0 to keep its start) and end_bar (its new last bar, or 0 to keep its end), loop with track, ` +
        `bar (any bar the clip or its repeats play) and end_bar (a whole number from 1, the last bar its repeats reach), unloop with track and bar (any ` +
        `bar the clip or its repeats play), fade_in or fade_out with track, bar (any bar the audio clip or its repeats play) and seconds ` +
        `(how long the fade lasts, 0 to take it off), crossfade with track, bar (any bar the audio clip or its repeats play) and seconds ` +
        `(how long it crossfades into the clip starting where it ends, 0 to take it off), create with track, start_bar and ` +
        `end_bar (whole numbers from 1, the end not before the start) and name ("" for the track's name), or import with track (an audio track, ` +
        `or "" for a new one) and bar (a whole number from 1, where the audio starts).`,
    );
  }
  return { request: change };
}

const MOST_A_VOLUME_HOLDS = 255;

const MALFORMED = "malformed";

type Malformed = typeof MALFORMED;

const barsNamed = (startBar: unknown, endBar: unknown) => startBar !== null || endBar !== null;

function barsOf(startBar: unknown, endBar: unknown): Bars | null | Malformed {
  if (!barsNamed(startBar, endBar)) return null;
  return isBarNumber(startBar) && isBarNumber(endBar) && startBar <= endBar ? { startBar, endBar } : MALFORMED;
}

function readRegion(fields: Fields, said: string): Checked<Bars> {
  const { start_bar, end_bar } = fields;
  if (!isBarNumber(start_bar) || !isBarNumber(end_bar)) {
    return refused(`INVALID_INPUT: start_bar and end_bar must be whole numbers from 1, got ${said}`);
  }
  return { request: { startBar: start_bar, endBar: end_bar } };
}

const isLabelOrNone = orNull(isText);

type Unsummarised<Request> = Request extends unknown ? Omit<Request, "summary"> : never;

function summarised<Request>(tool: string, fields: Fields, said: string, checked: Checked<Unsummarised<Request>>): Checked<Request> {
  if ("refusal" in checked) return checked;
  const { summary } = fields;
  if (!isName(summary)) {
    return refusedQuoting(
      said,
      `INVALID_INPUT: ${tool} needs summary: one or two sentences in plain words on what this changes in the music on the track, ` +
        `for example "${SUMMARY_EXAMPLE}", never a count of notes.`,
    );
  }
  return { request: { ...checked.request, summary: summary.trim() } as Request };
}

const writeNotes = (fields: Fields, said: string): Checked<ToolRequests["write_notes"]> =>
  summarised<ToolRequests["write_notes"]>("write_notes", fields, said, writeChecked(fields, said));

const copyBars = (fields: Fields, said: string): Checked<ToolRequests["copy_bars"]> => summarised<ToolRequests["copy_bars"]>("copy_bars", fields, said, copyChecked(fields, said));

const transformNotes = (fields: Fields, said: string): Checked<ToolRequests["transform_notes"]> =>
  summarised<ToolRequests["transform_notes"]>("transform_notes", fields, said, transformChecked(fields, said));

const putWordsOnNotes = (fields: Fields, said: string): Checked<ToolRequests["put_words_on_notes"]> =>
  summarised<ToolRequests["put_words_on_notes"]>("put_words_on_notes", fields, said, wordsPutChecked(fields, said));

function wordsPutChecked(fields: Fields, said: string): Checked<Unsummarised<ToolRequests["put_words_on_notes"]>> {
  const { target, track = null, start_bar, end_bar, words } = withNamesTrimmed(fields);
  const onBars = target === "bars" && isName(track) && isBarNumber(start_bar) && isBarNumber(end_bar);
  const onSelection = target === "selection" && track === null;
  if (!isText(words) || (!onSelection && !onBars)) {
    return refusedQuoting(
      said,
      'INVALID_INPUT: put_words_on_notes needs target ("selection", or "bars" with track, start_bar and end_bar; track is "" and the ' +
        'bars 0 with "selection") and words (the words to sing, one line of the song per line).',
    );
  }
  if (onBars) return { request: { target: "bars", track, startBar: start_bar, endBar: end_bar, words } };
  return { request: { target: "selection", words } };
}

function writeChecked(fields: Fields, said: string): Checked<Unsummarised<ToolRequests["write_notes"]>> {
  const { track, start_bar, end_bar, notes, variation, extend = false } = withNamesTrimmed(fields);
  if (
    !isName(track) ||
    !isText(notes) ||
    !isBarNumber(start_bar) ||
    !isBarNumber(end_bar) ||
    !isLabelOrNone(variation) ||
    !isBoolean(extend)
  ) {
    return refusedQuoting(
      said,
      "INVALID_INPUT: write_notes needs track (its name), start_bar and end_bar (whole numbers from 1), " +
        "notes (text, one note per line), variation (a short label, or empty for none) and extend (true or false).",
    );
  }
  return { request: { track, startBar: start_bar, endBar: end_bar, notes, variation: trimmed(variation), extend } };
}

const isTimes = (value: unknown): value is number => isWhole(value) && value >= 1 && value <= MAX_BARS;

const BAR_LINE = 0;

const isBeatOrBarLine = (value: unknown): value is number => isWhole(value) && value >= BAR_LINE;

const isTrackIfNeeded = (track: unknown, needed: boolean): track is string | null => (needed ? isName(track) : track === null);

const COPY_BARS_NEEDS =
  'INVALID_INPUT: copy_bars needs track (its name) with every_track false, or track "" with every_track true; from_start_bar, from_end_bar ' +
  `and to_start_bar (whole numbers from 1), to_track (the track the copies go on, or "" for the same track), times (a whole number from 1 to ${MAX_BARS}), variation (a ` +
  `label, or empty for none), extend (true or false), on_top (true or false) and to_beat (the beat of ` +
  `to_start_bar the first copy starts on, a whole number from 1, or 0 for the bar line), and source ("bars", or ` +
  `"selection" for the notes selected).`;

const SELECTION_COPIES_NO_BARS =
  'INVALID_INPUT: copy_bars with source "selection" copies the notes selected, not bars, so from_start_bar and ' +
  'from_end_bar are 0. To copy bars, give source "bars".';

const SELECTION_FROM_ITS_TRACK =
  'INVALID_INPUT: copy_bars with source "selection" copies the notes selected on their one track, so every_track is false, ' +
  "with track \"\" or the selection's track.";

const EVERY_TRACK_STAYS_PUT =
  'INVALID_INPUT: copy_bars with every_track true copies each track onto itself, so to_track is "". To copy one ' +
  "track's bars to another track, give track and to_track with every_track false.";

const SELECTION_GOES_ON_TOP =
  "INVALID_INPUT: a copy of the selection is added on top of what is there, as paste is, so on_top is true. To " +
  "replace what is there, clear those bars with write_notes in the same proposal first, then copy the selection on top.";

const STRAIGHT_AFTER_IS_ON_NO_BEAT =
  'INVALID_INPUT: copy_bars with source "selection" and to_start_bar 0 puts the copy straight after the selection, so ' +
  "to_beat is 0. To start the copy on a beat, give its bar as to_start_bar too.";

const STRAIGHT_AFTER_BAR = 0;

const isBarOrStraightAfter = (value: unknown): value is number => isWhole(value) && value >= STRAIGHT_AFTER_BAR;

function copyChecked(fields: Fields, said: string): Checked<Unsummarised<ToolRequests["copy_bars"]>> {
  const source = fields.source ?? "bars";
  if (source === "selection") return selectionCopyChecked(fields, said);
  if (source !== "bars") return refusedQuoting(said, COPY_BARS_NEEDS);
  if (fields.every_track === true && fields.to_track != null) return refusedQuoting(said, EVERY_TRACK_STAYS_PUT);
  const { track, to_track = null, every_track = false, from_start_bar, from_end_bar } = withNamesTrimmed(fields);
  const rest = copiedToChecked(fields, isBarNumber);
  if (!isBoolean(every_track) || !isTrackIfNeeded(track, !every_track) || !(to_track === null || isName(to_track)) || !isBarNumber(from_start_bar) || !isBarNumber(from_end_bar) || rest === null) {
    return refusedQuoting(said, COPY_BARS_NEEDS);
  }
  return { request: { ...rest, source, track, toTrack: to_track, fromStartBar: from_start_bar, fromEndBar: from_end_bar } };
}

function selectionBreach(fields: Fields): string | null {
  if (fields.from_start_bar != null || fields.from_end_bar != null) return SELECTION_COPIES_NO_BARS;
  if (fields.every_track === true) return SELECTION_FROM_ITS_TRACK;
  if (fields.on_top === false) return SELECTION_GOES_ON_TOP;
  const onABeat = isBeatOrBarLine(fields.to_beat) && fields.to_beat !== BAR_LINE;
  return fields.to_start_bar === STRAIGHT_AFTER_BAR && onABeat ? STRAIGHT_AFTER_IS_ON_NO_BEAT : null;
}

function selectionCopyChecked(fields: Fields, said: string): Checked<Unsummarised<ToolRequests["copy_bars"]>> {
  const breach = selectionBreach(fields);
  if (breach !== null) return refusedQuoting(said, breach);
  const { track = null, to_track = null, every_track = false } = withNamesTrimmed(fields);
  const rest = copiedToChecked(fields, isBarOrStraightAfter);
  if (!isBoolean(every_track) || !(track === null || isName(track)) || !(to_track === null || isName(to_track)) || rest === null) {
    return refusedQuoting(said, COPY_BARS_NEEDS);
  }
  return { request: { ...rest, source: "selection", track, toTrack: to_track, fromStartBar: 0, fromEndBar: 0 } };
}

function copiedToChecked(fields: Fields, isToBar: (value: unknown) => value is number) {
  const { to_start_bar, times, variation, extend = false, on_top } = withNamesTrimmed(fields);
  const to_beat = fields.to_beat ?? BAR_LINE;
  if (!isToBar(to_start_bar) || !isBeatOrBarLine(to_beat) || !isTimes(times) || !isLabelOrNone(variation) || !isBoolean(extend) || !isBoolean(on_top)) {
    return null;
  }
  return { toStartBar: to_start_bar, toBeat: to_beat, times, variation: trimmed(variation), extend, onTop: on_top };
}

const transformsOf = (operations: unknown): NoteTransform[] | null => {
  if (!Array.isArray(operations) || operations.length === 0) return null;
  const transforms = operations.map((each) => {
    const { operation, ...rest } = eachReadFor("transform_notes", "operations", each);
    return changeFrom(TRANSFORM_OPERATION_TABLE, operation, rest);
  });
  return transforms.every((transform) => transform !== null) ? transforms : null;
};

function transformChecked(fields: Fields, said: string): Checked<Unsummarised<ToolRequests["transform_notes"]>> {
  const { target, track, start_bar, end_bar, pitches = null, operations, extend = false } = withNamesTrimmed(fields);
  const transforms = transformsOf(operations);
  const onBars = target === "bars" && isName(track) && isBarNumber(start_bar) && isBarNumber(end_bar) && (pitches === null || isText(pitches));
  const onSelection = target === "selection" && pitches === null;
  if (!transforms || !isBoolean(extend) || (!onSelection && !onBars)) {
    return refusedQuoting(
      said,
      'INVALID_INPUT: transform_notes needs target ("selection", or "bars" with track, start_bar and end_bar, and pitches naming the ' +
        'pitches or pads to keep to, separated by commas, or "" for every pitch; pitches is "" unless target is "bars"), ' +
        `operations (a list of one or more, done in order, each an operation with its own value: ${OPERATIONS_SAID}; count is at most ${MAX_STEPS} either way) ` +
        "and extend (true or false).",
    );
  }
  if (onBars) return { request: { target: "bars", track, startBar: start_bar, endBar: end_bar, pitches: pitches ?? EVERY_PITCH, transforms, extend } };
  return { request: { target: "selection", transforms, extend } };
}

const isBarOrNone = orNull(isBarNumber);

const isTempoOrNone = orNull(isNumber);

const isVolume = (value: unknown): value is number => isWhole(value) && value >= 0 && value <= MOST_A_VOLUME_HOLDS;

const isVolumeOrLeft = orNull(isVolume);

const isKnown = (id: string, known: readonly Listed[]) => known.some((each) => each.id === id);

const noneAsked = (...values: unknown[]) => values.every((value) => value === null);

type CycleAsked = Pick<ProjectSettings, "cycleStartBar" | "cycleEndBar" | "cycleStartBeat" | "cycleEndBeat">;

const CYCLE_LEFT: CycleAsked = { cycleStartBar: null, cycleEndBar: null, cycleStartBeat: null, cycleEndBeat: null };

const isBeatOrNone = orNull(isBeatNumber);

function cycleAsked({
  cycle_start_bar: startBar,
  cycle_end_bar: endBar,
  cycle_start_beat: startBeat,
  cycle_end_beat: endBeat,
}: Fields): CycleAsked | null {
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

const asksForAnySetting = ({ timeSignature, lengthBars, cycleStartBar, cycleOn, tempoBpm, key, clearKey, masterVolume }: ProjectSettings) =>
  timeSignature !== null ||
  lengthBars !== null ||
  cycleStartBar !== null ||
  cycleOn !== null ||
  tempoBpm !== null ||
  key !== null ||
  clearKey ||
  masterVolume !== null;

const SET_PROJECT_NEEDS =
  `INVALID_INPUT: set_project needs at least one of time_signature (one of ${OFFERED_TIME_SIGNATURES.join(" ")}), length_bars (a whole number from 1), ` +
  "cycle_start_bar with cycle_end_bar (whole numbers from 1, both or neither; with them, cycle_start_beat and " +
  'cycle_end_beat, whole numbers from 1, for a cycle that starts or ends inside a bar), cycle ("on" or "off"), tempo_bpm (a number), ' +
  `the key (key_root, one of ${NOTE_NAMES.join(" ")}, with key_scale; or key_root "${NO_KEY}" with ` +
  `key_scale "${UNCHANGED}"), master_volume (a whole number from 0 to ${FULL_VOLUME}); ` +
  `0 leaves a setting alone, "${UNCHANGED}" leaves the time signature, the cycle or ` +
  `the key alone, and ${LEAVE_VOLUME} the master volume.`;

const TIME_SIGNATURE_WRITTEN = /^\s*(\d+)\s*\/\s*(\d+)\s*$/;

function timeSignatureAsked(asked: unknown): { timeSignature: TimeSignature | null } | null {
  if (asked === undefined || asked === null) return { timeSignature: null };
  const written = typeof asked === "string" && OFFERED_TIME_SIGNATURES.includes(asked.replace(/\s+/g, "")) ? TIME_SIGNATURE_WRITTEN.exec(asked) : null;
  return written ? { timeSignature: { numerator: Number(written[1]), denominator: Number(written[2]) } } : null;
}

function settingsAsked(asked: Fields): ProjectSettings | null {
  const { length_bars, tempo_bpm, key_root, key_scale, cycle: cycleOn = null, master_volume = null } = asked;
  const cycle = cycleAsked(asked);
  const key = keyAsked(key_root, key_scale);
  const meter = timeSignatureAsked(asked.time_signature);
  if (!meter || !isBarOrNone(length_bars) || !isTempoOrNone(tempo_bpm) || !cycle || !isSwitchOrLeft(cycleOn) || !key || !isVolumeOrLeft(master_volume)) return null;
  return {
    ...meter,
    lengthBars: length_bars,
    ...cycle,
    cycleOn,
    tempoBpm: tempo_bpm,
    ...key,
    masterVolume: master_volume,
  };
}

const noSuchScale = (scale: string) =>
  `INVALID_INPUT: there is no scale "${scale}". The scales are ${SCALES_THE_CORE_HAS.map((each) => each.id).join(", ")}.`;

function setProject(fields: Fields, said: string): Checked<ProjectSettings> {
  const settings = settingsAsked(fields);
  if (!settings || !asksForAnySetting(settings)) return refusedQuoting(said, SET_PROJECT_NEEDS);
  if (settings.key !== null && !isKnown(settings.key.scale, SCALES_THE_CORE_HAS)) return refused(noSuchScale(settings.key.scale));
  return { request: settings };
}

function changeTrack(fields: Fields, said: string): Checked<TrackChange> {
  const { operation, ...rest } = fields;
  const change = changeFrom(TRACK_OPERATION_TABLE, operation, withNamesTrimmed(rest));
  if (!change) {
    return refusedQuoting(
      said,
      "INVALID_INPUT: change_track needs operation with what it acts on: add with sound (and name, or empty to have it numbered by its place, \"Track 2\"), " +
        "duplicate with track (and name, or empty to have it named after the original), " +
        "rename with track and name, delete with track, " +
        "move with track and amount (the place to move it to among the tracks, from 1 at the top), set_sound with track and sound, " +
        `set_glide with track and amount (the glide time: a whole number of milliseconds from 0 to ${MOST_GLIDE_MS}), ` +
        `set_pan with track and amount (the pan: a whole number from -${HARD_SIDE}, hard left, to ${HARD_SIDE}, hard right, 0 at the centre), ` +
        'set_curve with setting (volume, pan, master_volume, send or control), track ("" for master_volume or the master\'s effects), ' +
        "name (for send, the bus sent to; for control, the knob as plugin_controls lists it), amount (for control, the effect's place among the strip's effects, from 1) and points (a list of " +
        '{at, value, bend}, at a moment such as "3.2.000", value a whole number, or for control the knob\'s value in its units or one of its named values as a string, ' +
        "and bend one from -100 to 100, 0 straight; an empty list clears the curve), " +
        "change_point with setting, track, name (for send or control), amount (for control) and points (the point as it is, then what it becomes, or alone to delete it), " +
        "set_plugin with track and plugin (the id of an instrument plugin SAW has found), clear_plugin with track, " +
        'add_effect with track ("" for the master) and plugin (the id of an effect plugin SAW has found), ' +
        'remove_effect with track ("" for the master) and amount (the effect\'s place among its effects, from 1), ' +
        'move_effect with track ("" for the master), amount (the effect\'s place among its effects, from 1) and name (the track to move it onto, last among its effects, or "" for the master), ' +
        'effect_off or effect_on with track ("" for the master) and amount (the effect\'s place among its effects, from 1), ' +
        'set_sound_settings with track and sound_settings (settings and values, such as "breath 0.3, vibrato 0.01", or "default"), ' +
        `set_plugin_controls with track ("" for the master), amount (0 for the instrument plugin, n for effect n) and controls (each control's name as plugin_controls lists it ` +
        'with its value, such as "Cutoff 1200, Shape Saw"), add_bus with name (or empty to have it numbered, "Bus 1"), ' +
        "rename_bus with track (the bus) and name, delete_bus with track (the bus), route with track and name (the bus it goes to, or empty for Master), " +
        `set_send with track (the track or bus sending), name (the bus it sends to) and amount (0 to ${MOST_SENT}), ` +
        "or remove_send with track and name (the bus it sends to).",
    );
  }
  if ("sound" in change && !isKnown(change.sound, soundsTheCoreHas())) {
    return refused(`INVALID_INPUT: there is no sound "${change.sound}". The sounds are ${idsWithNames(soundsTheCoreHas())}.`);
  }
  return { request: change };
}

const isSwitchOrLeft = orNull(isBoolean);

function mixTrack(fields: Fields, said: string): Checked<MixChange> {
  const { track, muted, soloed, volume } = withNamesTrimmed(fields);
  if (!isName(track) || !isSwitchOrLeft(muted) || !isSwitchOrLeft(soloed) || !isVolumeOrLeft(volume) || noneAsked(muted, soloed, volume)) {
    return refusedQuoting(
      said,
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

const isSelectHow = (value: unknown): value is SelectHow => SELECT_HOWS.some((how) => how === value);

const howAsked = (how: unknown): SelectHow | Malformed => (how === null ? REPLACE : isSelectHow(how) ? how : MALFORMED);

function namedNotesAsked({ lines, startBar, endBar, how }: SelectionFields): ViewChange["select"] | Malformed {
  const asked = howAsked(how);
  return isText(lines) && !barsNamed(startBar, endBar) && asked !== MALFORMED ? { namedNotes: lines, how: asked } : MALFORMED;
}

const isBeatOrWholeBar = orNull(isBeatNumber);

function pitchesInBarsAsked({ startBar, endBar, startBeat, endBeat, pitches, how }: SelectionFields): ViewChange["select"] | Malformed {
  const bars = barsOf(startBar, endBar);
  const named = pitches ?? EVERY_PITCH;
  const asked = howAsked(how);
  if (bars === null || bars === MALFORMED || !isText(named) || !isBeatOrWholeBar(startBeat) || !isBeatOrWholeBar(endBeat) || asked === MALFORMED) {
    return MALFORMED;
  }
  return { ...bars, startBeat, endBeat, pitches: named, how: asked };
}

interface SelectionFields {
  select: unknown;
  startBar: unknown;
  endBar: unknown;
  startBeat: unknown;
  endBeat: unknown;
  lines: unknown;
  pitches: unknown;
  how: unknown;
}

const anyGivenOnlyWithBars = ({ pitches, startBeat, endBeat }: SelectionFields) => pitches !== null || startBeat !== null || endBeat !== null;

function selectionAsked(fields: SelectionFields): ViewChange["select"] | Malformed {
  const { select, startBar, endBar } = fields;
  if (select === "notes") return anyGivenOnlyWithBars(fields) ? MALFORMED : namedNotesAsked(fields);
  if (fields.lines !== null) return MALFORMED;
  if (select === "bars") return pitchesInBarsAsked(fields);
  if (anyGivenOnlyWithBars(fields) || fields.how !== null) return MALFORMED;
  if (select === "clip") return clipAsked(startBar, endBar);
  if (barsNamed(startBar, endBar)) return MALFORMED;
  return isNoneOrLeft(select) ? select : MALFORMED;
}

const isRecordInput = (value: unknown): value is RecordInput => RECORD_INPUTS.some((input) => input === value);

const isRecordInputOrLeft = orNull(isRecordInput);

const isThemeOrLeft = orNull(isTheme);

const isClickPart =
  ({ min, max }: { min: number; max: number }) =>
  (value: unknown): value is number =>
    isWhole(value) && value >= min && value <= max;

const isClickVolumeOrLeft = orNull(isClickPart(CLICK_RANGES.volume));

const isClickLengthOrLeft = orNull(isClickPart(CLICK_RANGES.lengthMs));

const isClickSemitones = isClickPart(CLICK_RANGES.semitones);

function clickPitchAsked(pitch: unknown): number | null | typeof MALFORMED {
  if (pitch === null) return null;
  const semitones = isText(pitch) && /^\s*[-+]?\d+\s*$/.test(pitch) ? Number(pitch) : pitch;
  return isClickSemitones(semitones) ? semitones : MALFORMED;
}

const isPaneSizeOrLeft =
  (pane: Pane) =>
  (size: unknown): size is number | null =>
    size === null || (isWhole(size) && size >= PANE_LIMITS[pane].least && size <= PANE_LIMITS[pane].most);

const LAYOUT_ACTIONS: readonly LayoutAction[] = ["save", "update", "delete"];

const isLayoutActionOrLeft = (action: unknown): action is LayoutAction | null => action === null || LAYOUT_ACTIONS.some((each) => each === action);

function toolbarHiddenAsked(hidden: unknown): ToolbarHidden | null | typeof MALFORMED {
  if (hidden === null) return null;
  if (!Array.isArray(hidden) || !hidden.every(isToolbarItem)) return MALFORMED;
  return hidden;
}

const STRIP_ICONS: readonly string[] = STRIP_ENTRIES.map((entry) => entry.id);

const isStripIcon = (icon: unknown): icon is StripEntryId => typeof icon === "string" && STRIP_ICONS.includes(icon);

function stripAsked(strip: unknown): StripEntryId[] | null | typeof MALFORMED {
  if (strip === null) return null;
  if (!Array.isArray(strip) || !strip.every(isStripIcon) || new Set(strip).size !== strip.length) return MALFORMED;
  return strip;
}

function setView(fields: Fields, said: string): Checked<ToolRequests["set_view"]> {
  const { track, grid, show_start_bar, show_end_bar, select, select_start_bar, select_end_bar, select_start_beat, select_end_beat, select_notes, select_pitches, select_how, record_input, key_snap, metronome, count_in, record_snap, clips_strip, sound_menus, click_volume, click_pitch, click_length, pan_knobs = null, notes_behind_switches = null, theme = null, colours = null, toolbar_hidden = null, strip = null, track_list_width = null, chat_width = null, song_map_height = null, layout = null, layout_action = null } =
    withNamesTrimmed(fields);
  const toolbarHidden = toolbarHiddenAsked(toolbar_hidden);
  const stripIcons = stripAsked(strip);
  const clickPitch = clickPitchAsked(click_pitch);
  const gridTicks = gridAsked(grid);
  const bars = barsOf(show_start_bar, show_end_bar);
  const selection = selectionAsked({
    select,
    startBar: select_start_bar,
    endBar: select_end_bar,
    startBeat: select_start_beat,
    endBeat: select_end_beat,
    lines: select_notes,
    pitches: select_pitches,
    how: select_how,
  });
  if (
    !isNameOrNone(track) ||
    gridTicks === MALFORMED ||
    bars === MALFORMED ||
    selection === MALFORMED ||
    !isRecordInputOrLeft(record_input) ||
    !isSwitchOrLeft(key_snap) ||
    !isSwitchOrLeft(metronome) ||
    !isSwitchOrLeft(count_in) ||
    !isSwitchOrLeft(record_snap) ||
    !isSwitchOrLeft(clips_strip) ||
    !isSwitchOrLeft(sound_menus) ||
    !isClickVolumeOrLeft(click_volume) ||
    clickPitch === MALFORMED ||
    !isClickLengthOrLeft(click_length) ||
    !isSwitchOrLeft(pan_knobs) ||
    !isSwitchOrLeft(notes_behind_switches) ||
    !isThemeOrLeft(theme) ||
    toolbarHidden === MALFORMED ||
    stripIcons === MALFORMED ||
    !isPaneSizeOrLeft("trackList")(track_list_width) ||
    !isPaneSizeOrLeft("chat")(chat_width) ||
    !isPaneSizeOrLeft("songMap")(song_map_height) ||
    !isNameOrNone(layout) ||
    !isNameOrNone(colours) ||
    !isLayoutActionOrLeft(layout_action) ||
    (layout_action !== null && layout === null) ||
    noneAsked(track, gridTicks, bars, selection, record_input, key_snap, metronome, count_in, record_snap, clips_strip, sound_menus, click_volume, clickPitch, click_length, pan_knobs, notes_behind_switches, theme, toolbarHidden, stripIcons, track_list_width, chat_width, song_map_height, layout, colours)
  ) {
    return refusedQuoting(
      said,
      "INVALID_INPUT: set_view takes at least one of track (a track's name, or empty to leave it), grid " +
        `(${Object.keys(STEP_TICKS).join(", ")}, or "${UNCHANGED}"), show_start_bar with show_end_bar (whole numbers from 1 ` +
        `in order, or both 0), select ("${UNCHANGED}", "none", "bars" with select_start_bar and ` +
        `select_end_bar, and select_pitches naming the pitches or pads to keep to, separated by commas, or "" for every pitch; "clip" with select_start_bar alone; or "notes" with select_notes naming them, one per line; select_how is "${REPLACE}" to make those notes the selection, or with "bars" or "notes" "add" to add them to it or "remove" to take them out of it, and "${REPLACE}" otherwise; select_pitches is "" unless select is "bars"; with "bars", select_start_beat and select_end_beat are the first beat of the first bar and the last beat of the last bar, whole numbers from 1, or 0 for the whole bar, and are 0 otherwise), record_input ("keys", "voice", or "${UNCHANGED}"), ` +
        `key_snap ("on", "off", or "${UNCHANGED}"), metronome ("on", "off", or "${UNCHANGED}"), count_in ("on", "off", or "${UNCHANGED}"), record_snap ("on", "off", or "${UNCHANGED}"), clips_strip ("on", "off", or "${UNCHANGED}"), sound_menus ("on", "off", or "${UNCHANGED}"), ` +
        `click_volume (a whole number from 0 to 100, or -1), click_pitch (a whole number of semitones from -12 to 12, or "${UNCHANGED}"), click_length (a whole number of milliseconds from 10 to 100, or 0), ` +
        `pan_knobs ("on", "off", or "${UNCHANGED}"), notes_behind_switches ("on", "off", or "${UNCHANGED}"), ` +
        `theme ("system", "light", "dark", or "${UNCHANGED}"), colours (a colour theme's name, or a saw-theme: line and a name for it, or empty to leave it), ` +
        `toolbar_hidden (every toolbar control to hide, from ${TOOLBAR_ITEMS.map((item) => `"${item}"`).join(", ")}; [] to show them all, or ["${UNCHANGED}"]), ` +
        `strip (the icons on the strip, in order, each once, from ${STRIP_ICONS.map((icon) => `"${icon}"`).join(", ")}; [] for none, or ["${UNCHANGED}"]), ` +
        `track_list_width (the track list's width, a whole number of pixels from ${PANE_LIMITS.trackList.least} to ${PANE_LIMITS.trackList.most}, or 0), chat_width (the chat's width, a whole number of pixels from ${PANE_LIMITS.chat.least} to ${PANE_LIMITS.chat.most}, or 0), ` +
        `song_map_height (the song map's most height, a whole number of pixels from ${PANE_LIMITS.songMap.least} to ${PANE_LIMITS.songMap.most}, or 0), ` +
        'layout ("Write" or "Mix", SAW\'s own, or a saved layout\'s name, or empty to leave it) ' +
        'and layout_action ("apply" to apply that layout, or with a name "save" to save the layout in the window under it, "update" to make that saved layout the one in the window, or "delete" to delete it).',
    );
  }
  return { request: { track, gridTicks, bars, select: selection, recordInput: record_input, keySnap: key_snap, metronome, countIn: count_in, recordSnap: record_snap, clipsShown: clips_strip, soundMenus: sound_menus, clickVolume: click_volume, clickPitch, clickLength: click_length, panKnobs: pan_knobs, behindSwitches: notes_behind_switches, theme, colours: colours?.trim() ?? null, toolbarHidden, strip: stripIcons, trackListWidth: track_list_width, chatWidth: chat_width, songMapHeight: song_map_height, layout, layoutAction: layout_action } };
}

function setNotesBehind(fields: Fields, said: string): Checked<ToolRequests["set_notes_behind"]> {
  const { all, track, on_others, others_here } = withNamesTrimmed(fields);
  const forATrack = !noneAsked(on_others, others_here);
  if (
    !isSwitchOrLeft(all) ||
    !isSwitchOrLeft(on_others) ||
    !isSwitchOrLeft(others_here) ||
    !isTrackIfNeeded(track, forATrack) ||
    noneAsked(all, on_others, others_here)
  ) {
    return refusedQuoting(
      said,
      'INVALID_INPUT: set_notes_behind needs at least one of all ("on" or "off"), or track (its name) with ' +
        `on_others and others_here ("on", "off", or "${UNCHANGED}" to leave one).`,
    );
  }
  return { request: { behindAll: all, behindTrack: track, onOthers: on_others, othersHere: others_here } };
}

const SET_ASIDE_OPERATION_TABLE = everyListedOperation<Readonly<Record<string, (proposal: unknown) => SetAsideRequest | null>>>("the fake core's", "set_aside_proposals", {
  list: (proposal) => (proposal === null ? { operation: "list" } : null),
  bring_back: (proposal) => (isProposalNumber(proposal) ? { operation: "bring_back", proposal } : null),
});

function setAsideAsked(operation: unknown, proposal: unknown): SetAsideRequest | null {
  return typeof operation === "string" && Object.hasOwn(SET_ASIDE_OPERATION_TABLE, operation) ? SET_ASIDE_OPERATION_TABLE[operation](proposal) : null;
}

function setAsideProposals(fields: Fields, said: string): Checked<SetAsideRequest> {
  const asked = setAsideAsked(fields.operation, fields.proposal);
  if (!asked) {
    return refusedQuoting(
      said,
      'INVALID_INPUT: set_aside_proposals needs operation "list" with proposal 0, or "bring_back" with proposal ' +
        `(the number "list" gives, a whole number from 1).`,
    );
  }
  return { request: asked };
}

function pickVariation(fields: Fields, said: string): Checked<ToolRequests["pick_variation"]> {
  const { track, variation } = withNamesTrimmed(fields);
  if (!isNameOrNone(track) || !isName(variation)) {
    return refusedQuoting(
      said,
      "INVALID_INPUT: pick_variation needs variation (the label of one of the open proposal's variations) and track " +
        `(the name of a track the proposal changes, or "" to pick it for every track).`,
    );
  }
  return { request: { track: track ?? "", variation: variation.trim() } };
}

const MOST_EFFECTS_ASKED = 65_535;

const isPlace = (value: unknown): value is number => isWhole(value) && value >= 0 && value <= MOST_EFFECTS_ASKED;

const isWordsOrNone = orNull(isText);

const isTrackOrMaster = orNull(isText);

function pluginControls(fields: Fields, said: string): Checked<ToolRequests["plugin_controls"]> {
  const { track, place, words } = fields;
  if (!isTrackOrMaster(track) || !isPlace(place) || !isWordsOrNone(words)) {
    return refusedQuoting(
      said,
      `INVALID_INPUT: plugin_controls needs track (a track's or a bus's name, or "" for the master), place (0 for the track's instrument plugin, ` +
        `n for its effect n) and words (words to narrow the list, or "" for every control).`,
    );
  }
  return { request: { track: (track ?? "").trim(), place, words: (words ?? "").trim() } };
}

const OLD_REVERB_FIELDS: readonly (readonly [string, string])[] = [
  ["reverb_size", "the reverb's size"],
  ["reverb_mix", "the reverb's mix"],
  ["send_knobs", "the reverb send knob"],
];

const isGiven = (value: unknown) => value !== undefined && value !== null;

const namesNoBus = (name: unknown) => !isText(name) || name.trim() === "";

function namedOfTheOldReverb({ operation, setting, name, ...fields }: Fields): string | null {
  const field = OLD_REVERB_FIELDS.find(([named]) => isGiven(fields[named]));
  if (field) return field[1];
  if (!namesNoBus(name)) return null;
  if (operation === "set_send") return "the reverb send";
  if ((operation === "set_curve" || operation === "change_point") && setting === "send") return "the reverb send's curve";
  return null;
}

function refusedIfNamingTheOldReverb<Request>(check: (fields: Fields, said: string) => Checked<Request>) {
  return (fields: Fields, said: string): Checked<Request> => {
    const what = namedOfTheOldReverb(fields);
    if (what === null) return check(fields, said);
    return {
      refusal: `INVALID_INPUT: nothing was changed: SAW's old shared reverb was taken out, so ${what} is gone. For reverb, put a reverb on a bus, SAW's Reverb with its Mix at 100 or a reverb plugin, and send tracks to that bus with sends.`,
    };
  };
}

export const FAKE_TOOL_CHECKS: { readonly [Tool in ToolName]: (fields: Fields, said: string) => Checked<ToolRequests[Tool]> } = {
  read_region: readRegion,
  write_notes: writeNotes,
  copy_bars: copyBars,
  transform_notes: transformNotes,
  put_words_on_notes: putWordsOnNotes,
  set_project: refusedIfNamingTheOldReverb(setProject),
  change_track: refusedIfNamingTheOldReverb(changeTrack),
  change_clip: changeClip,
  mix_track: mixTrack,
  set_view: refusedIfNamingTheOldReverb(setView),
  set_notes_behind: setNotesBehind,
  set_aside_proposals: setAsideProposals,
  pick_variation: pickVariation,
  plugin_controls: pluginControls,
};

export function fakeCoreRequest<Tool extends ToolName>(tool: Tool, fields: Fields, said: string): ToolRequests[Tool] {
  const checked: Checked<ToolRequests[Tool]> = FAKE_TOOL_CHECKS[tool](fields, said);
  if ("refusal" in checked) throw checked.refusal;
  return checked.request;
}
