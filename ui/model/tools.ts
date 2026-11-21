// The tools the model can call. This ticket has one: reading notes.

import type { Bridge } from "../bridge";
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
