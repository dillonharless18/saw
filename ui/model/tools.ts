// The tools the model can call: reading notes, and proposing new ones.

import type { Bridge, ProjectView } from "../bridge";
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

/**
 * `write_notes`: the model's only way to change the music, and it only
 * proposes. `onProposed` receives the project carrying the proposal.
 * `answering` is the proposal already written while answering the current
 * question, if any: a labelled variation joins it, so the alternatives the
 * model offers for one request end up in one proposal.
 */
export function writeNotesTool(
  bridge: Pick<Bridge, "writeNotes">,
  onProposed: (project: ProjectView) => void,
  answering: () => number | null = () => null,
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
        },
        required: ["track", "start_bar", "end_bar", "notes", "variation"],
        additionalProperties: false,
      },
    },
    async run(input) {
      // Model output: check it before it reaches the core.
      const { track, start_bar, end_bar, notes, variation = null } = (input ?? {}) as Record<string, unknown>;
      // An empty label means none, as null does.
      const blank = variation === null || (typeof variation === "string" && variation.trim() === "");
      const labelled = typeof variation === "string" && !blank;
      if (
        typeof track !== "string" ||
        typeof notes !== "string" ||
        !isBarNumber(start_bar) ||
        !isBarNumber(end_bar) ||
        !(blank || labelled)
      ) {
        throw new Error(
          "INVALID_INPUT: write_notes needs track (text), start_bar and end_bar (whole numbers from 1), " +
            `notes (text, one note per line) and variation (a short label, or null). Got ${JSON.stringify(input)}`,
        );
      }
      let result;
      try {
        result = await bridge.writeNotes({
          track,
          startBar: start_bar,
          endBar: end_bar,
          notes,
          variation: labelled ? (variation as string).trim() : null,
          into: labelled ? answering() : null,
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
