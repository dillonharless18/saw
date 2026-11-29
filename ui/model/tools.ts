// The tools the model can call: reading notes, proposing new ones,
// changing the project's settings, and changing its tracks. There is none for saving, opening or
// creating a project: those stay with the user.

import type { BarsCopy, Bridge, MixChange, NoteRef, NoteTransform, ProjectView, ScaleInfo, SettingsResult, SoundView, TrackChange } from "../bridge";
import { messageOf } from "../errors";
import { NO_VIEW_CHANGE, type Bars, type ViewChange, type ViewChanged } from "../viewChange";
import { NOTE_NAMES } from "../pianoRoll/noteText";
import type { Tool } from "./chat";
import { changeFrom, operationsChecking, type Operation } from "./operationFields";

/** Highest bar number the core's 32-bit bar count can take. */
const MAX_BAR = 0xffff_ffff;

/**
 * What the core answers `call` with. A refusal is passed on in the core's
 * own words, which are written for the model to act on.
 */
async function fromCore<T>(call: Promise<T>): Promise<T> {
  try {
    return await call;
  } catch (error) {
    throw new Error(messageOf(error));
  }
}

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
const LEAVE_VOLUME = -1;
/**
 * What a field of words says to leave a thing as it is: the key, the Grid,
 * the selection, a switch. A word, since Anthropic's API refuses a list of
 * choices (`enum`) on a field that may also be null.
 */
const UNCHANGED = "unchanged";
/** What an on/off field holds: on, off, or left as it is. */
const SWITCH = ["on", "off", UNCHANGED] as const;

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

const isBarNumber = (value: unknown): value is number => isWhole(value) && value >= 1 && value <= MAX_BAR;

/** `read_region`: the model's only way to see the music. */
export function readRegionTool(bridge: Pick<Bridge, "readRegion">): Tool {
  return {
    spec: {
      name: "read_region",
      description:
        "Read the notes that start in a range of bars, on every track, as text: under each track's name, one " +
        "note per line with its position (bar.beat.tick), pitch, length and velocity (on a drum kit's track " +
        "the pad that is hit stands in place of the pitch), all under the tempo, time signature and loop. " +
        "Bars count from 1 and the range includes both ends. Use it to look at any part of the music " +
        "the user's message did not already include.",
      inputSchema: {
        type: "object",
        properties: {
          start_bar: { type: "integer", description: "First bar to read, counted from 1." },
          end_bar: { type: "integer", description: "Last bar to read, inclusive." },
        },
        required: ["start_bar", "end_bar"],
        additionalProperties: false,
      },
    },
    async run(input) {
      // Model output: check it before it reaches the core.
      const { start_bar, end_bar } = (input ?? {}) as Record<string, unknown>;
      if (!isBarNumber(start_bar) || !isBarNumber(end_bar)) {
        throw new Error(`INVALID_INPUT: start_bar and end_bar must be whole numbers from 1, got ${JSON.stringify(input)}`);
      }
      return fromCore(bridge.readRegion(start_bar, end_bar));
    },
  };
}

/** The proposals a write could join, by id. */
export interface Proposals {
  /** The one already written while answering the current question, if any. */
  answering(): number | null;
  /** The one open right now, whichever question produced it, if any. */
  open(): number | null;
}

export const NO_PROPOSALS: Proposals = { answering: () => null, open: () => null };

/**
 * `write_notes`: the model's way to write notes out (it can also transform
 * ones that exist, with `transform_notes`), and it only proposes. `onProposed` receives the project carrying the proposal.
 *
 * A labelled variation joins the proposal already written for the current
 * question, so the alternatives offered for one request end up together.
 * With `extend`, the first of them joins the proposal that is already open
 * from an earlier question instead of starting a new one.
 */
export function writeNotesTool(
  bridge: Pick<Bridge, "writeNotes">,
  onProposed: (project: ProjectView) => void,
  proposals: Proposals = NO_PROPOSALS,
): Tool {
  return {
    spec: {
      name: "write_notes",
      description:
        "Propose new notes for a range of bars on one track. Every note on that track that starts in those bars " +
        "is replaced by the notes you give, so include the notes that should stay as well as the ones you change " +
        "or add. Nothing changes until the user accepts: the proposal is shown to them over their editor. To " +
        "change several tracks for one request, call it once for each track: the calls you make while answering " +
        "one message are collected into one proposal, which the user hears, accepts or rejects as a whole. A " +
        "further call for a track already in it adds to that track's part: the bars you name are rewritten, and " +
        "what you proposed for its other bars stays, so a long part can be written a stretch at a time. The " +
        "first call of an answer replaces a proposal left open by an earlier message, unless extend is true. To " +
        "offer alternatives, give each a different `variation` label, on every call that belongs to it: each " +
        "variation can itself change several tracks, and the user picks one. Calls with a label and calls " +
        "without are never mixed in one proposal: mixing them is refused. Read the " +
        "bars first (the user's message or read_region) so you know what is there. Notes use the same line " +
        "format read_region returns.",
      inputSchema: {
        type: "object",
        properties: {
          track: {
            type: "string",
            description: 'The track\'s name exactly as the user\'s message and read_region list it, for example "Synth".',
          },
          start_bar: { type: "integer", description: "First bar to replace, counted from 1." },
          end_bar: { type: "integer", description: "Last bar to replace, inclusive." },
          notes: {
            type: "string",
            description:
              "The notes for those bars, one per line: bar.beat.tick pitch length velocity, for example " +
              "`5.1.000 C3 1/8 v96`. On a drum kit's track the pad that is hit goes in place of the pitch, for " +
              "example `5.1.000 kick 1/16 v100` (the pads are listed with the track; a pitch is refused there). " +
              "Each must start inside the bar range. An empty string clears the bars.",
          },
          variation: {
            type: "string",
            description:
              'Empty ("") for a single proposal. When offering several alternatives, a short distinct label for this ' +
              'one, such as "1", "2", "3" or a word or two ("sparser"). Reusing a label replaces that variation.',
          },
          extend: {
            type: "boolean",
            description:
              "Whether to add to the proposal that is already open from an earlier message (the user's message " +
              "says when one is). true keeps it and adds this to it: another track's notes, one more variation, " +
              "or a variation redone; use it when the user asks for that. false starts a new proposal, discarding " +
              "an open one. Within one answer your calls are collected whatever this says.",
          },
        },
        required: ["track", "start_bar", "end_bar", "notes", "variation", "extend"],
        additionalProperties: false,
      },
    },
    async run(input) {
      // Model output: check it before it reaches the core.
      const { track, start_bar, end_bar, notes, variation = null, extend = false } = (input ?? {}) as Record<
        string,
        unknown
      >;
      // An empty label means none, as null does.
      const blank = variation === null || (typeof variation === "string" && variation.trim() === "");
      const labelled = typeof variation === "string" && !blank;
      if (
        typeof track !== "string" ||
        typeof notes !== "string" ||
        !isBarNumber(start_bar) ||
        !isBarNumber(end_bar) ||
        !(blank || labelled) ||
        typeof extend !== "boolean"
      ) {
        throw new Error(
          "INVALID_INPUT: write_notes needs track (text), start_bar and end_bar (whole numbers from 1), " +
            "notes (text, one note per line), variation (a short label, or empty for none) and extend (true or false). " +
            `Got ${JSON.stringify(input)}`,
        );
      }
      // The proposal this write belongs to: the one this answer has started,
      // else (when extending) the one already open. The core joins it if it is
      // of the same kind: a plain write a plain proposal, a labelled one a set.
      const joining = proposals.answering() ?? (extend ? proposals.open() : null);
      const result = await fromCore(
  bridge.writeNotes({
            track,
            startBar: start_bar,
            endBar: end_bar,
            notes,
            variation: labelled ? (variation as string).trim() : null,
            into: joining,
          }),
      );
      onProposed(result.project);
      return result.summary;
    },
  };
}

/** The steps notes can be quantised to, by name, in ticks (960 to a quarter note): the Grid menu's. */
const STEPS: Record<string, number> = { "1/4": 960, "1/8": 480, "1/16": 240, "1/32": 120 };
/** What `step` says when the operation is not a quantise. A word: see `UNCHANGED`. */
const NO_STEP = "none";
/** The quietest and loudest a note can be made. */
const MIN_VELOCITY = 1;
const MAX_VELOCITY = 127;

/** The furthest a transpose can go: from the lowest note there is to the highest. */
const MAX_SEMITONES = 127;
/** The most velocities, and lengths, can be scaled by: enough to take the softest note to the hardest. */
const MAX_PERCENT = 12_700;

const OPERATIONS = [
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
const MAX_STEPS = 32_000;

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

/**
 * `transform_notes`: the model changes notes that exist (transpose, quantise,
 * move, length, velocity) without writing them out again. Like `write_notes` it only
 * proposes, and `onProposed` receives the project carrying the proposal.
 * `selected` gives the notes that were selected when the question was asked.
 */
export function transformNotesTool(
  bridge: Pick<Bridge, "transformNotes">,
  onProposed: (project: ProjectView) => void,
  selected: () => readonly NoteRef[],
): Tool {
  return {
    spec: {
      name: "transform_notes",
      description:
        "Change notes that are already there, all in the same way, without writing them out: transpose them, " +
        "quantise their starts to the grid, move them earlier or later, change their length, or change how hard " +
        "they are played. Use it in place of write_notes " +
        "whenever the request is to move, tighten or re-weight existing notes and not to change which notes " +
        "there are: it is exact, and it leaves every other note untouched. Like write_notes it changes nothing: " +
        "it opens a proposal the user hears and accepts or rejects, in place of one that is still open, and it " +
        "cannot be one of several variations. Act on the user's selection, or on every note of a track that " +
        "starts in a range of bars. One operation per call, and calls do not add up: each is worked out from " +
        "the music as it is and replaces the proposal before it. For two kinds of change at once (up a fifth " +
        "and quieter), write the result out with write_notes instead.",
      inputSchema: {
        type: "object",
        properties: {
          target: {
            type: "string",
            enum: ["selection", "bars"],
            description:
              'Which notes: "selection" for the notes the user had selected when they asked (their message lists ' +
              'them), or "bars" for the notes that start in start_bar to end_bar on track.',
          },
          track: {
            type: "string",
            description:
              'With "bars": the track\'s name exactly as the user\'s message and read_region list it, for example ' +
              '"Synth". Otherwise "".',
          },
          start_bar: { type: "integer", description: 'With "bars": the first bar, counted from 1. Otherwise 0.' },
          end_bar: { type: "integer", description: 'With "bars": the last bar, inclusive. Otherwise 0.' },
          operation: {
            type: "string",
            enum: [...OPERATIONS],
            description:
              "transpose: move every pitch by semitones (refused on a drum kit's track, whose hits are pads, not " +
              "pitches: use shift_pad there). shift_pad: move every hit on a drum kit's track count pads up the " +
              "kit's list of pads or (negative count) down, keeping when and how hard it is hit; refused on a track " +
              "of pitches, and for a hit it would take past the top or bottom pad. move: shift every start by count steps of step, later or (negative count) earlier; " +
              "lengths are kept, and a note must stay inside the project. For whole bars work the count out from " +
              "the time signature (in 4/4 a bar is 4 of 1/4; in 6/8 it is 6 of 1/8). set_length: make every note " +
              "count steps of step long. change_length: make every note count steps of step longer or (negative " +
              "count) shorter, each from its own length. scale_length: make every note percent per cent as long " +
              "as now (50 for staccato, 200 for twice as long). The three length operations are refused on a drum " +
              "kit's track, where a hit's length changes nothing. quantise: move every start to the nearest step (lengths " +
              "are kept). set_velocity: play every note at velocity. scale_velocity: play every note percent " +
              "per cent as hard as now, keeping their differences.",
          },
          semitones: {
            type: "integer",
            description:
              "For transpose: how many semitones up (12 is an octave, 7 a fifth) or, negative, down. Otherwise 0. " +
              "It moves every note the same distance, so it can take notes out of the project's key.",
          },
          step: {
            type: "string",
            enum: [...Object.keys(STEPS), NO_STEP],
            description:
              "For quantise: the step to snap to, as a note value. For move, set_length and change_length: the " +
              `note value that count is in. Otherwise "${NO_STEP}".`,
          },
          count: {
            type: "integer",
            description:
              "For move: how many steps later (2 with step 1/16 is an eighth later) or, negative, earlier. For " +
              "set_length: how many steps long, from 1 (4 with step 1/4 is a whole note). For change_length: how " +
              "many steps longer or, negative, shorter. For shift_pad: how many pads up the kit's list (1 takes a " +
              `kick to the snare) or, negative, down. At most ${MAX_STEPS} either way. Otherwise 0.`,
          },
          velocity: {
            type: "integer",
            description: `For set_velocity: ${MIN_VELOCITY} (softest) to ${MAX_VELOCITY} (hardest). Otherwise 0.`,
          },
          percent: {
            type: "integer",
            description:
              "For scale_velocity: 100 leaves the notes as they are, 80 makes them a little softer, 120 a little " +
              `harder; each stays within ${MIN_VELOCITY} to ${MAX_VELOCITY}. For scale_length: 100 leaves the ` +
              "lengths as they are, 50 halves them. Otherwise 0.",
          },
        },
        required: ["target", "track", "start_bar", "end_bar", "operation", "semitones", "step", "count", "velocity", "percent"],
        additionalProperties: false,
      },
    },
    async run(input) {
      // Model output: check it before it reaches the core.
      const {
        target,
        track = null,
        start_bar = null,
        end_bar = null,
        operation,
        ...fields
      } = inUse(input, { track: "", start_bar: NOT_IN_USE, end_bar: NOT_IN_USE, semitones: NOT_IN_USE, count: NOT_IN_USE, velocity: NOT_IN_USE, percent: NOT_IN_USE });
      const transform = changeFrom(TRANSFORM_OPERATION_TABLE, operation, fields);
      const inBars = target === "bars" && typeof track === "string" && isBarNumber(start_bar) && isBarNumber(end_bar);
      if (!transform || !(target === "selection" || inBars)) {
        throw new Error(
          'INVALID_INPUT: transform_notes needs target ("selection", or "bars" with track, start_bar and end_bar), ' +
            `and operation with its own value: ${OPERATIONS_SAID}; count is at most ${MAX_STEPS} either way. ` +
            `Got ${JSON.stringify(input)}`,
        );
      }
      const notes = target === "selection" ? [...selected()] : null;
      if (notes !== null && notes.length === 0) {
        throw new Error(
          'INVALID_INPUT: nothing is selected, so there is no selection to transform. Use target "bars" with a ' +
            "track and a range of bars.",
        );
      }
      const result = await fromCore(
  bridge.transformNotes({
            notes,
            track: inBars ? (track as string) : null,
            startBar: inBars ? (start_bar as number) : null,
            endBar: inBars ? (end_bar as number) : null,
            transform,
          }),
      );
      onProposed(result.project);
      return result.summary;
    },
  };
}

/** The most bars a project can have, and its tempo range, as in the core (said in the tool's description). */
const MAX_BARS = 999;
const MIN_TEMPO = 20;
const MAX_TEMPO = 300;

const isNumber = (value: unknown): value is number => typeof value === "number" && Number.isFinite(value);

/** What `key_root` says to take the project out of its key. */
const NO_KEY = "none";

/**
 * `set_project`: the model changes the project's length, loop, tempo and
 * key. Unlike a note edit it is not proposed: it takes effect at once, as
 * one undo step, and `onApplied` receives what changed so the chat can show
 * it with an Undo. `scales` are the scales the core has, for the model to
 * choose from; before they are known a scale is taken by name and the core
 * judges it.
 */
export function setProjectTool(
  bridge: Pick<Bridge, "setProject">,
  onApplied: (result: SettingsResult) => void,
  scales: readonly ScaleInfo[] = [],
): Tool {
  const scaleIds = scales.map((scale) => scale.id);
  return {
    spec: {
      name: "set_project",
      description:
        "Change the project's settings: its length in bars, the bars that loop, the tempo, and the key. Give the ones " +
        `to change and 0 for the rest ("${UNCHANGED}" for the key); any combination in one call is one step for the user to undo. ` +
        "It takes effect at once (it is not a proposal): the user hears it, sees what changed in the chat, " +
        "and can undo it there. Length, then loop, then tempo are applied in that order, so the loop may " +
        "name bars that only exist at the new length. Shortening the project hides the notes beyond the new " +
        "end without deleting them; lengthening brings them back. The current values are in the user's " +
        `message. Limits: 1 to ${MAX_BARS} bars; ${MIN_TEMPO} to ${MAX_TEMPO} bpm. The key is a guide for the user ` +
        "and for you (its notes are marked on the piano roll); setting it changes no notes.",
      inputSchema: {
        type: "object",
        properties: {
          length_bars: {
            type: "integer",
            description: "The project's new length in bars, or 0 to leave it.",
          },
          loop_start_bar: {
            type: "integer",
            description: "First bar of the loop, counted from 1, or 0 to leave the loop. Give both loop bars or neither.",
          },
          loop_end_bar: {
            type: "integer",
            description: "Last bar of the loop, inclusive (the same as loop_start_bar to loop one bar), or 0.",
          },
          tempo_bpm: {
            type: "number",
            description:
              "The new tempo in quarter notes a minute (whatever the time signature), or 0 to leave it. " +
              "Fractions are allowed.",
          },
          key_root: {
            type: "string",
            enum: [...NOTE_NAMES, NO_KEY, UNCHANGED],
            description:
              `The root of the key to put the project in, written with sharps (A# for B flat); "${NO_KEY}" to take ` +
              `it out of its key; or "${UNCHANGED}" to leave the key as it is. A note needs key_scale with it.`,
          },
          key_scale: {
            type: "string",
            // Listed once the core has said what they are.
            ...(scaleIds.length > 0 ? { enum: [...scaleIds, UNCHANGED] } : {}),
            description:
              `The scale of the key, with a key_root note; "${UNCHANGED}" with "${NO_KEY}" or to leave the key as it is.` +
              (scales.length > 0 ? ` One of: ${scales.map((scale) => `${scale.id} (${scale.name})`).join(", ")}.` : ""),
          },
        },
        required: ["length_bars", "loop_start_bar", "loop_end_bar", "tempo_bpm", "key_root", "key_scale"],
        additionalProperties: false,
      },
    },
    async run(input) {
      // Model output: check it before it reaches the core.
      const {
        length_bars = null,
        loop_start_bar = null,
        loop_end_bar = null,
        tempo_bpm = null,
        key_root = UNCHANGED,
        key_scale = UNCHANGED,
      } = inUse(input, { length_bars: NOT_IN_USE, loop_start_bar: NOT_IN_USE, loop_end_bar: NOT_IN_USE, tempo_bpm: NOT_IN_USE });
      // The key: left alone, cleared ("none" and no scale), or a note with a scale. Null says unchanged too.
      const unchanged = (value: unknown) => value === UNCHANGED || value === null;
      const root = typeof key_root === "string" ? NOTE_NAMES.indexOf(key_root) : -1;
      const keyLeft = unchanged(key_root) && unchanged(key_scale);
      const keyCleared = key_root === NO_KEY && unchanged(key_scale);
      const keySet = root >= 0 && typeof key_scale === "string" && key_scale !== UNCHANGED;
      const barOrNull = (value: unknown) => value === null || isBarNumber(value);
      const wellFormed =
        barOrNull(length_bars) &&
        barOrNull(loop_start_bar) &&
        barOrNull(loop_end_bar) &&
        (tempo_bpm === null || isNumber(tempo_bpm)) &&
        // Both ends of the loop, or neither.
        (loop_start_bar === null) === (loop_end_bar === null) &&
        (keyLeft || keyCleared || keySet);
      const asksForSomething = length_bars !== null || loop_start_bar !== null || tempo_bpm !== null || !keyLeft;
      if (!wellFormed || !asksForSomething) {
        throw new Error(
          "INVALID_INPUT: set_project needs at least one of length_bars (a whole number from 1), " +
            "loop_start_bar with loop_end_bar (whole numbers from 1, both or neither), tempo_bpm (a number) and " +
            `the key (key_root, one of ${NOTE_NAMES.join(" ")}, with key_scale; or key_root "${NO_KEY}" with ` +
            `key_scale "${UNCHANGED}"); 0 leaves a setting alone, and "${UNCHANGED}" leaves the key alone. ` +
            `Got ${JSON.stringify(input)}`,
        );
      }
      if (keySet && scaleIds.length > 0 && !scaleIds.includes(key_scale as string)) {
        throw new Error(
          `INVALID_INPUT: there is no scale "${key_scale}". The scales are ${scaleIds.join(", ")}.`,
        );
      }
      const result = await fromCore(
  bridge.setProject({
            lengthBars: length_bars as number | null,
            loopStartBar: loop_start_bar as number | null,
            loopEndBar: loop_end_bar as number | null,
            tempoBpm: tempo_bpm as number | null,
            key: keySet ? { root, scale: key_scale as string } : null,
            clearKey: keyCleared,
          }),
      );
      onApplied(result);
      return result.summary;
    },
  };
}

/** What `change_track` can do to the tracks, one at a call. */
const TRACK_OPERATIONS = ["add", "duplicate", "rename", "delete", "set_sound"] as const;
/** What `sound` says when the operation is not one that names a sound. A word: see `UNCHANGED`. */
const NO_SOUND = "none";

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

/**
 * `change_track`: the model adds, duplicates, renames or deletes a track,
 * or changes what one plays. Like `set_project` it is not proposed: it takes effect at
 * once, as one undo step, and `onApplied` receives what changed so the chat
 * can show it with an Undo. `sounds` are the sounds the core has, for the
 * model to choose from; before they are known a sound is taken by its word
 * and the core judges it.
 */
export function changeTrackTool(
  bridge: Pick<Bridge, "changeTrack">,
  onApplied: (result: SettingsResult) => void,
  sounds: readonly SoundView[] = [],
): Tool {
  const soundIds = sounds.map((sound) => sound.id);
  return {
    spec: {
      name: "change_track",
      description:
        "Change the project's tracks: add one, duplicate one, rename one, delete one, or change what one plays. One change per " +
        "call. It takes effect at once (it is not a proposal): the user sees what changed in the chat and can undo " +
        "it there. An added track is empty: propose its notes with write_notes afterwards, by its name. A " +
        "duplicate plays the same notes at the same level as the track it copies, so the two together are that " +
        "part twice as loud until one is changed. The editor is left on the track the user was looking at. Deleting a " +
        "track deletes its notes with it, so delete only when the user has asked, in so many words, for that track " +
        "to be deleted: never to tidy up, to make room, or because it is empty. A " +
        "track that has notes cannot be changed to or from the drum kit (its notes would mean something else): add " +
        "a new track with the sound wanted instead. Any change here but a rename discards a proposal of yours that " +
        "is still open.",
      inputSchema: {
        type: "object",
        properties: {
          operation: {
            type: "string",
            enum: [...TRACK_OPERATIONS],
            description:
              'add: a new track playing sound, called name (or named for its sound if name is ""). duplicate: a ' +
              'copy of track straight after it, with its notes, sound and settings, called name (or "<track> copy" ' +
              'if name is ""): for doubling a part, or for trying a change on a copy. rename: call ' +
              "track name. delete: take track away with its notes. set_sound: have track play sound.",
          },
          track: {
            type: "string",
            description:
              "For duplicate, rename, delete and set_sound: the track's name exactly as the user's message lists it, or as this " +
              'tool\'s result gave it if you have just added, duplicated or renamed it. For add: "".',
          },
          name: {
            type: "string",
            description:
              'For rename: the new name. For duplicate: the copy\'s name, or "" for "<track> copy". For add: the name to give the track, or "" to have it named for its sound ' +
              '("Bass", then "Bass 2"). No two tracks have the same name. Otherwise "".',
          },
          sound: {
            type: "string",
            // Listed once the core has said what they are.
            ...(soundIds.length > 0 ? { enum: [...soundIds, NO_SOUND] } : {}),
            description:
              `For add and set_sound: what the track plays. Otherwise "${NO_SOUND}".` +
              (sounds.length > 0 ? ` One of: ${sounds.map((sound) => `${sound.id} (${sound.name})`).join(", ")}.` : ""),
          },
        },
        required: ["operation", "track", "name", "sound"],
        additionalProperties: false,
      },
    },
    async run(input) {
      // Model output: check it before it reaches the core.
      const { operation, ...fields } = inUse(input, { track: "", name: "", sound: NO_SOUND });
      const change = changeFrom(TRACK_OPERATION_TABLE, operation, fields);
      if (!change) {
        throw new Error(
          "INVALID_INPUT: change_track needs operation with what it acts on: add with sound (and name, or empty to have it named for its sound), " +
            "duplicate with track (and name, or empty to have it named after the original), " +
            "rename with track and name, delete with track, or set_sound with track and sound. " +
            `Got ${JSON.stringify(input)}`,
        );
      }
      if ("sound" in change && soundIds.length > 0 && !soundIds.includes(change.sound)) {
        throw new Error(
          `INVALID_INPUT: there is no sound "${change.sound}". The sounds are ` +
            `${sounds.map((each) => `${each.id} (${each.name})`).join(", ")}.`,
        );
      }
      const result = await fromCore(bridge.changeTrack(change));
      onApplied(result);
      return result.summary;
    },
  };
}

/**
 * `copy_bars`: the model's Duplicate and copy and paste. It puts the notes
 * of a run of bars again somewhere else, once or several times in a row, on
 * one track or on all of them, and like `write_notes` it only proposes:
 * `onProposed` receives the project carrying the proposal, and `proposals`
 * says which one a call joins.
 */
export function copyBarsTool(
  bridge: Pick<Bridge, "copyBars">,
  onProposed: (project: ProjectView) => void,
  proposals: Proposals = NO_PROPOSALS,
): Tool {
  return {
    spec: {
      name: "copy_bars",
      description:
        "Copy the notes of a range of bars to another place, once or several times in a row, without writing them " +
        "out: what Duplicate and copy and paste are to the user. Use it to repeat a bar or a section, and to lay a " +
        'section out along a long project. On one track, or with every_track true on every track at once (a whole ' +
        "section). The notes that start in from_start_bar to from_end_bar are put again starting at to_start_bar, " +
        "`times` times back to back, in place of whatever starts in those bars (with every track, a track that is " +
        "silent in the bars copied becomes silent in the bars copied to). Like write_notes it changes nothing: it " +
        "goes into the proposal, with your other calls of this answer, and the user accepts or rejects the whole. " +
        "It can copy notes you have proposed in this same answer (write a section with write_notes, then lay it " +
        "out with copy_bars), and to make a copy differ, write_notes the bars that should differ afterwards. The " +
        "copies must not land on the bars being copied, and must fit in the project: make it longer with " +
        "set_project first if they do not.",
      inputSchema: {
        type: "object",
        properties: {
          track: {
            type: "string",
            description:
              'The track to copy on, named exactly as the user\'s message lists it. "" only with every_track true.',
          },
          every_track: {
            type: "boolean",
            description:
              "true to copy the bars of every track at once (a whole section), with track empty; false to copy on " +
              "the one track named. Said outright, so that a track left out by mistake is never a copy of all of them.",
          },
          from_start_bar: { type: "integer", description: "First bar to copy, counted from 1." },
          from_end_bar: { type: "integer", description: "Last bar to copy, inclusive." },
          to_start_bar: { type: "integer", description: "The bar the first copy starts at." },
          times: {
            type: "integer",
            description:
              "How many copies, back to back from to_start_bar: 1 for one. Copying bars 1 to 4 to bar 5 three times " +
              "fills bars 5 to 16.",
          },
          variation: {
            type: "string",
            description:
              'Empty ("") unless the proposal is a set of labelled variations: then the label of the variation this copy ' +
              "belongs to, whose notes it copies.",
          },
          extend: {
            type: "boolean",
            description:
              "As for write_notes: true adds this to the proposal already open from an earlier message (and can " +
              "copy what that proposes); false starts a new proposal if this is the first call of your answer. " +
              "Within one answer your calls are collected whatever this says.",
          },
        },
        required: ["track", "every_track", "from_start_bar", "from_end_bar", "to_start_bar", "times", "variation", "extend"],
        additionalProperties: false,
      },
    },
    async run(input) {
      // Model output: check it before it reaches the core.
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
      // No label, once blank ones are counted as none.
      const blank = variation === null;
      const wellFormed =
        // Every track, said outright, or one track by name: never the first by leaving the name out.
        typeof every_track === "boolean" &&
        (every_track ? track === null : isName(track)) &&
        isBarNumber(from_start_bar) &&
        isBarNumber(from_end_bar) &&
        isBarNumber(to_start_bar) &&
        isWhole(times) &&
        times >= 1 &&
        times <= MAX_BARS &&
        (blank || typeof variation === "string") &&
        typeof extend === "boolean";
      if (!wellFormed) {
        throw new Error(
          'INVALID_INPUT: copy_bars needs track (its name) with every_track false, or track "" with every_track true; from_start_bar, from_end_bar ' +
            `and to_start_bar (whole numbers from 1), times (a whole number from 1 to ${MAX_BARS}), variation (a ` +
            `label, or empty for none) and extend (true or false). Got ${JSON.stringify(input)}`,
        );
      }
      const copy: BarsCopy = {
        track: track as string | null,
        fromStartBar: from_start_bar as number,
        fromEndBar: from_end_bar as number,
        toStartBar: to_start_bar as number,
        times: times as number,
        variation: blank ? null : (variation as string).trim(),
        into: proposals.answering() ?? (extend ? proposals.open() : null),
      };
      const result = await fromCore(bridge.copyBars(copy));
      onProposed(result.project);
      return result.summary;
    },
  };
}

/** The top of a track's fader, as a percentage: where it plays as written. */
const FULL_VOLUME = 100;
/** The largest number the core's volume field can carry; anything over `FULL_VOLUME` it refuses, with a reason. */
const MOST_A_VOLUME_HOLDS = 255;

/**
 * `mix_track`: the model's M, S and fader. It sets a track's mute, solo and
 * volume at once. They are saved with the project and are not undo steps,
 * so there is no card: `onChanged` receives the project, whose track list
 * shows what was set.
 */
export function mixTrackTool(bridge: Pick<Bridge, "mixTrack">, onChanged: (project: ProjectView) => void): Tool {
  return {
    spec: {
      name: "mix_track",
      description:
        "Set how a track is heard: mute it, solo it, or set its volume, as the user does with the M and S " +
        `switches and the fader on each track. Give the ones to change, and "${UNCHANGED}" (${LEAVE_VOLUME} for the volume) for the rest; one track per call. ` +
        "It takes effect at once (it is not a proposal) and the user sees it in the track list. It is saved with " +
        "the project but, unlike your other changes, it is not an undo step: to take it back, set it back. A muted " +
        "track is silent. While any track is soloed, only soloed tracks are heard. The volume only turns a track " +
        `down: ${FULL_VOLUME} is the top of the fader, where the track plays as written, and 0 is silent. A track ` +
        "already at the top cannot be made louder; the others can be turned down, which is for the user to ask for. " +
        "The user's message says how each track is set where that is not as it starts (unmuted, not soloed, " +
        "volume 100).",
      inputSchema: {
        type: "object",
        properties: {
          track: { type: "string", description: "The track's name exactly as the user's message lists it." },
          muted: { type: "string", enum: [...SWITCH], description: `"on" to mute the track, "off" to unmute it, "${UNCHANGED}" to leave it.` },
          soloed: { type: "string", enum: [...SWITCH], description: `"on" to solo the track, "off" to end its solo, "${UNCHANGED}" to leave it.` },
          volume: {
            type: "integer",
            description: `The fader's position, 0 (silent) to ${FULL_VOLUME} (as written), or ${LEAVE_VOLUME} to leave it.`,
          },
        },
        required: ["track", "muted", "soloed", "volume"],
        additionalProperties: false,
      },
    },
    async run(input) {
      // Model output: check it before it reaches the core.
      const { track, muted = null, soloed = null, volume = null } = inUse(input, { volume: LEAVE_VOLUME }, ["muted", "soloed"]);
      const onOrLeft = (value: unknown): value is boolean | null => value === null || typeof value === "boolean";
      // A volume past the top of the fader is the core's to refuse: it says what to do about one.
      const aVolume = isWhole(volume) && volume >= 0 && volume <= MOST_A_VOLUME_HOLDS;
      const asksForSomething = muted !== null || soloed !== null || volume !== null;
      if (!isName(track) || !onOrLeft(muted) || !onOrLeft(soloed) || !(volume === null || aVolume) || !asksForSomething) {
        throw new Error(
          'INVALID_INPUT: mix_track needs track (its name) and at least one of muted ("on" or "off"), soloed ("on" ' +
            `or "off") and volume (a whole number from 0 to ${FULL_VOLUME}); "${UNCHANGED}" leaves a switch as it is, and ${LEAVE_VOLUME} the volume. ` +
            `Got ${JSON.stringify(input)}`,
        );
      }
      const change: MixChange = { track, muted, soloed, volumePercent: volume as number | null };
      const result = await fromCore(bridge.mixTrack(change));
      onChanged(result.project);
      return result.summary;
    },
  };
}

/** What a view tool's result says after what was done: that the music is as it was. */
const ONLY_THE_VIEW =
  "This is the user's view of the project: the music has not changed, and there is nothing here to undo.";

/** The range of bars two inputs give, if they are two bar numbers in order; null if both are null. */
function barsOf(startBar: unknown, endBar: unknown): Bars | null | "malformed" {
  if (startBar === null && endBar === null) return null;
  return isBarNumber(startBar) && isBarNumber(endBar) && startBar <= endBar ? { startBar, endBar } : "malformed";
}

/**
 * `set_view`: the model changes what the user is looking at in the editor
 * (which track, the Grid step, which bars, which notes are selected), as
 * the user does by hand. None of it is saved or undone. `onView` carries it
 * out and says what it came to, or throws in words for the model;
 * `onSelected` is told the selection when it was set, since that is then
 * what "the selection" means to the model's other tools.
 */
export function setViewTool(
  onView: (change: ViewChange) => Promise<ViewChanged>,
  onSelected: (selection: NoteRef[]) => void = () => {},
): Tool {
  return {
    spec: {
      name: "set_view",
      description:
        "Change what the user is looking at in the editor, as they do by hand: which track is showing, the Grid " +
        "step (where their clicks land and how far the arrow keys move a note), which bars are in view (to zoom " +
        "or scroll to a passage; every bar of the project to show it all), and which notes are selected. Give " +
        `the ones to change and "", 0 or "${UNCHANGED}" for the rest. It changes nothing in the music and is not ` +
        "a proposal. Use it when the user asks (\"show me the bass\", \"zoom in on bars 5 to 8\", \"select the " +
        "last two bars\"). Do not change the track showing or the selection unasked: the user is working there, " +
        "showing another track lets go of what they had selected, and what is selected is what their next key " +
        "(Delete, the arrows) acts on. Selecting notes makes them the selection for transform_notes too. A " +
        "proposal already brings a track it changes into view, so do not use this to show what you proposed.",
      inputSchema: {
        type: "object",
        properties: {
          track: {
            type: "string",
            description: 'The track to show in the editor, named exactly as the user\'s message lists it, or "" to leave it.',
          },
          grid: {
            type: "string",
            enum: [...Object.keys(STEPS), UNCHANGED],
            description: `The Grid step, as a note value, or "${UNCHANGED}".`,
          },
          show_start_bar: { type: "integer", description: "First bar to bring into view, counted from 1, or 0." },
          show_end_bar: { type: "integer", description: "Last bar to bring into view, inclusive, or 0. Give both or neither." },
          select: {
            type: "string",
            enum: [UNCHANGED, "none", "bars"],
            description:
              `"none" to select nothing; "bars" to select the notes that start in select_start_bar to ` +
              `select_end_bar of the track showing (the one named in track, if you name one); or "${UNCHANGED}".`,
          },
          select_start_bar: { type: "integer", description: 'With select "bars": the first bar. Otherwise 0.' },
          select_end_bar: { type: "integer", description: 'With select "bars": the last bar, inclusive. Otherwise 0.' },
        },
        required: ["track", "grid", "show_start_bar", "show_end_bar", "select", "select_start_bar", "select_end_bar"],
        additionalProperties: false,
      },
    },
    async run(input) {
      // Model output: check it before it reaches the app.
      const {
        track = null,
        grid = UNCHANGED,
        show_start_bar = null,
        show_end_bar = null,
        select = UNCHANGED,
        select_start_bar = null,
        select_end_bar = null,
      } = inUse(input, { track: "", show_start_bar: NOT_IN_USE, show_end_bar: NOT_IN_USE, select_start_bar: NOT_IN_USE, select_end_bar: NOT_IN_USE });
      const shown = barsOf(show_start_bar, show_end_bar);
      const picked = barsOf(select_start_bar, select_end_bar);
      // Null says unchanged too, as it does for the settings of `set_project`.
      const leaves = (value: unknown) => value === UNCHANGED || value === null;
      const aGrid = leaves(grid) || (typeof grid === "string" && Object.hasOwn(STEPS, grid));
      // The bars to select go with "bars", and with nothing else.
      const aSelect =
        (select === "bars" && picked !== null && picked !== "malformed") ||
        ((leaves(select) || select === "none") && picked === null);
      const asksForNothing = track === null && leaves(grid) && shown === null && leaves(select);
      if (!(track === null || isName(track)) || !aGrid || shown === "malformed" || !aSelect || asksForNothing) {
        throw new Error(
          "INVALID_INPUT: set_view takes at least one of track (a track's name, or empty to leave it), grid " +
            `(${Object.keys(STEPS).join(", ")}, or "${UNCHANGED}"), show_start_bar with show_end_bar (whole numbers from 1 ` +
            `in order, or both 0), and select ("${UNCHANGED}", "none", or "bars" with select_start_bar and ` +
            `select_end_bar). Got ${JSON.stringify(input)}`,
        );
      }
      const change: ViewChange = {
        ...NO_VIEW_CHANGE,
        track: track as string | null,
        gridTicks: leaves(grid) ? null : STEPS[grid as string],
        bars: shown as Bars | null,
        select: select === "none" ? "none" : select === "bars" ? (picked as Bars) : null,
      };
      const { done, selection } = await onView(change);
      if (selection !== null) onSelected(selection);
      return `Done: ${done.join("; ")}. ${ONLY_THE_VIEW}`;
    },
  };
}

/**
 * `set_notes_behind`: the model sets the switches for other tracks' notes,
 * drawn faintly behind the track being edited: the one for all tracks, and
 * each track's own two. They are saved with the project and are not undo
 * steps. `onView` carries it out, as for `set_view`.
 */
export function setNotesBehindTool(onView: (change: ViewChange) => Promise<ViewChanged>): Tool {
  return {
    spec: {
      name: "set_notes_behind",
      description:
        "Set whether other tracks' notes are drawn faintly behind the track the user is editing: the switches in " +
        "their track list. `all` is the switch for every track at once (\"Show other tracks\"). For one track, " +
        "name it in `track` and give on_others (whether its notes are drawn behind the other tracks) and " +
        `others_here (whether the other tracks' notes are drawn behind it). Give the ones to change and "${UNCHANGED}" ` +
        "for the rest. A track's own switches have no effect while `all` is off. Notes are only ever drawn " +
        "behind a track of the same kind: a drum kit's hits are not drawn behind a track of pitches, nor pitches " +
        "behind a kit. It is saved with the project and is not an undo step. Use it when the user asks (\"hide " +
        "the other tracks\", \"show me the bass behind the chords\").",
      inputSchema: {
        type: "object",
        properties: {
          all: {
            type: "string",
            enum: [...SWITCH],
            description: `"on" to draw other tracks' notes behind the track showing at all, "off" for none, "${UNCHANGED}" to leave it.`,
          },
          track: {
            type: "string",
            description: 'The track on_others and others_here are for, named exactly as the user\'s message lists it. Otherwise "".',
          },
          on_others: {
            type: "string",
            enum: [...SWITCH],
            description: `Whether that track's notes are drawn behind the other tracks: "on", "off", or "${UNCHANGED}".`,
          },
          others_here: {
            type: "string",
            enum: [...SWITCH],
            description: `Whether the other tracks' notes are drawn behind that track: "on", "off", or "${UNCHANGED}".`,
          },
        },
        required: ["all", "track", "on_others", "others_here"],
        additionalProperties: false,
      },
    },
    async run(input) {
      // Model output: check it before it reaches the app.
      const { all = null, track = null, on_others = null, others_here = null } = inUse(input, { track: "" }, ["all", "on_others", "others_here"]);
      const onOrLeft = (value: unknown): value is boolean | null => value === null || typeof value === "boolean";
      const forATrack = on_others !== null || others_here !== null;
      // A track's switches need the track, and a track named needs a switch to set.
      const wellFormed =
        onOrLeft(all) && onOrLeft(on_others) && onOrLeft(others_here) && (forATrack ? isName(track) : track === null);
      if (!wellFormed || (all === null && !forATrack)) {
        throw new Error(
          'INVALID_INPUT: set_notes_behind needs at least one of all ("on" or "off"), or track (its name) with ' +
            `on_others and others_here ("on", "off", or "${UNCHANGED}" to leave one). Got ${JSON.stringify(input)}`,
        );
      }
      const change: ViewChange = {
        ...NO_VIEW_CHANGE,
        behindAll: all as boolean | null,
        behindTrack: track as string | null,
        onOthers: on_others as boolean | null,
        othersHere: others_here as boolean | null,
      };
      const { done } = await onView(change);
      return `Done: ${done.join("; ")}. It is saved with the project and is not an undo step. ${ONLY_THE_VIEW}`;
    },
  };
}

export interface ToolWiring {
  bridge: Pick<Bridge, "readRegion" | "writeNotes" | "copyBars" | "transformNotes" | "setProject" | "changeTrack" | "mixTrack">;
  scales: readonly ScaleInfo[];
  sounds: readonly SoundView[];
  proposals: Proposals;
  asked: () => readonly NoteRef[];
  onProposed: (project: ProjectView) => void;
  onApplied: (result: SettingsResult) => void;
  onMixed: (project: ProjectView) => void;
  onView: (change: ViewChange) => Promise<ViewChanged>;
  onSelected: (selection: NoteRef[]) => void;
}

export function claudeTools({ bridge, scales, sounds, proposals, asked, onProposed, onApplied, onMixed, onView, onSelected }: ToolWiring): Tool[] {
  return [
    readRegionTool(bridge),
    writeNotesTool(bridge, onProposed, proposals),
    copyBarsTool(bridge, onProposed, proposals),
    transformNotesTool(bridge, onProposed, asked),
    setProjectTool(bridge, onApplied, scales),
    changeTrackTool(bridge, onApplied, sounds),
    mixTrackTool(bridge, onMixed),
    setViewTool(onView, onSelected),
    setNotesBehindTool(onView),
  ];
}
