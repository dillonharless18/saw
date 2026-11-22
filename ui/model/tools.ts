// The tools the model can call: reading notes, proposing new ones, and
// changing the project's settings. There is none for saving, opening or
// creating a project: those stay with the user.

import type { Bridge, ProjectView, SettingsResult } from "../bridge";
import { messageOf } from "../errors";
import type { Tool } from "./chat";

/** Highest bar number the core's 32-bit bar count can take. */
const MAX_BAR = 0xffff_ffff;

const isBarNumber = (value: unknown): value is number =>
  typeof value === "number" && Number.isInteger(value) && value >= 1 && value <= MAX_BAR;

/** `read_region`: the model's only way to see the music. */
export function readRegionTool(bridge: Pick<Bridge, "readRegion">): Tool {
  return {
    spec: {
      name: "read_region",
      description:
        "Read the notes that start in a range of bars, as text: one note per line with its position " +
        "(bar.beat.tick), pitch, length and velocity, under the tempo, time signature and loop. " +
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
      try {
        return await bridge.readRegion(start_bar, end_bar);
      } catch (error) {
        // The core explains a bad range in words the model can act on.
        throw new Error(messageOf(error));
      }
    },
  };
}

/** The proposals a labelled variation could join, by id. */
export interface Proposals {
  /** The one already written while answering the current question, if any. */
  answering(): number | null;
  /** The one open right now, whichever question produced it, if any. */
  open(): number | null;
}

const NO_PROPOSALS: Proposals = { answering: () => null, open: () => null };

/**
 * `write_notes`: the model's only way to change the notes, and it only
 * proposes. `onProposed` receives the project carrying the proposal.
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
        "or add. Nothing changes until the user accepts: the proposal is shown to them over the piano roll, and " +
        "a new call replaces a proposal that is still open. To offer alternatives, call it once for each with " +
        "a different `variation` label: they are collected into one proposal and the user picks one. Read the " +
        "bars first (the user's message or read_region) so you know what is there. Notes use the same line " +
        "format read_region returns.",
      inputSchema: {
        type: "object",
        properties: {
          track: { type: "string", description: 'The track\'s name as read_region shows it, for example "Synth".' },
          start_bar: { type: "integer", description: "First bar to replace, counted from 1." },
          end_bar: { type: "integer", description: "Last bar to replace, inclusive." },
          notes: {
            type: "string",
            description:
              "The notes for those bars, one per line: bar.beat.tick pitch length velocity, for example " +
              "`5.1.000 C3 1/8 v96`. Each must start inside the bar range. An empty string clears the bars.",
          },
          variation: {
            type: ["string", "null"],
            description:
              "null for a single proposal. When offering several alternatives, a short distinct label for this " +
              'one, such as "1", "2", "3" or a word or two ("sparser"). Reusing a label replaces that variation.',
          },
          extend: {
            type: "boolean",
            description:
              "Only matters with a variation label. true adds this variation to the set that is already open " +
              "(the user's message says when one is), keeping the others; use it when the user asks for one " +
              "more, or to redo one of them. false starts a new set, discarding an open one.",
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
            "notes (text, one note per line), variation (a short label, or null) and extend (true or false). " +
            `Got ${JSON.stringify(input)}`,
        );
      }
      // The set this variation belongs to: the one this answer has started,
      // else (when extending) the one already open.
      const joining = proposals.answering() ?? (extend ? proposals.open() : null);
      let result;
      try {
        result = await bridge.writeNotes({
          track,
          startBar: start_bar,
          endBar: end_bar,
          notes,
          variation: labelled ? (variation as string).trim() : null,
          into: labelled ? joining : null,
        });
      } catch (error) {
        // The core explains what is wrong with the notes in words the model can act on.
        throw new Error(messageOf(error));
      }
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

/**
 * `set_project`: the model changes the project's length, loop and tempo.
 * Unlike a note edit it is not proposed: it takes effect at once, as one
 * undo step, and `onApplied` receives what changed so the chat can show it
 * with an Undo.
 */
export function setProjectTool(bridge: Pick<Bridge, "setProject">, onApplied: (result: SettingsResult) => void): Tool {
  return {
    spec: {
      name: "set_project",
      description:
        "Change the project's settings: its length in bars, the bars that loop, and the tempo. Give the ones " +
        "to change and null for the rest; any combination in one call is one step for the user to undo. " +
        "It takes effect at once (it is not a proposal): the user hears it, sees what changed in the chat, " +
        "and can undo it there. Length, then loop, then tempo are applied in that order, so the loop may " +
        "name bars that only exist at the new length. Shortening the project hides the notes beyond the new " +
        "end without deleting them; lengthening brings them back. The current values are in the user's " +
        `message. Limits: 1 to ${MAX_BARS} bars; ${MIN_TEMPO} to ${MAX_TEMPO} bpm.`,
      inputSchema: {
        type: "object",
        properties: {
          length_bars: {
            type: ["integer", "null"],
            description: "The project's new length in bars, or null to leave it.",
          },
          loop_start_bar: {
            type: ["integer", "null"],
            description: "First bar of the loop, counted from 1, or null to leave the loop. Give both loop bars or neither.",
          },
          loop_end_bar: {
            type: ["integer", "null"],
            description: "Last bar of the loop, inclusive (the same as loop_start_bar to loop one bar), or null.",
          },
          tempo_bpm: {
            type: ["number", "null"],
            description:
              "The new tempo in quarter notes a minute (whatever the time signature), or null to leave it. " +
              "Fractions are allowed.",
          },
        },
        required: ["length_bars", "loop_start_bar", "loop_end_bar", "tempo_bpm"],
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
      } = (input ?? {}) as Record<string, unknown>;
      const barOrNull = (value: unknown) => value === null || isBarNumber(value);
      const wellFormed =
        barOrNull(length_bars) &&
        barOrNull(loop_start_bar) &&
        barOrNull(loop_end_bar) &&
        (tempo_bpm === null || isNumber(tempo_bpm)) &&
        // Both ends of the loop, or neither.
        (loop_start_bar === null) === (loop_end_bar === null);
      const asksForSomething = length_bars !== null || loop_start_bar !== null || tempo_bpm !== null;
      if (!wellFormed || !asksForSomething) {
        throw new Error(
          "INVALID_INPUT: set_project needs at least one of length_bars (a whole number from 1), " +
            "loop_start_bar with loop_end_bar (whole numbers from 1, both or neither) and tempo_bpm (a number); " +
            `null leaves a setting alone. Got ${JSON.stringify(input)}`,
        );
      }
      let result;
      try {
        result = await bridge.setProject({
          lengthBars: length_bars as number | null,
          loopStartBar: loop_start_bar as number | null,
          loopEndBar: loop_end_bar as number | null,
          tempoBpm: tempo_bpm as number | null,
        });
      } catch (error) {
        // The core says what is allowed in words the model can act on.
        throw new Error(messageOf(error));
      }
      onApplied(result);
      return result.summary;
    },
  };
}
