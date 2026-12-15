import { describe, expect, it } from "vitest";

import type { TaughtSoundView } from "../../bridge";
import { NOTHING_TAUGHT } from "./teaching";
import { colourName, dropMoves, soundShownName, stacksOf, teachingViewKept, timeLine } from "./teachingViews";

const sound = (id: number, pad: string, hits: [number | null, number | null][], colour = id): TaughtSoundView => ({
  id,
  pad,
  colour,
  name: null,
  hits: hits.map(([phrase, seconds]) => ({ phrase, seconds })),
});

describe("the teaching screen's views", () => {
  it("names a sound by its pad and colour until it is renamed", () => {
    expect(soundShownName(sound(0, "snare", [], 0))).toBe("Snare · blue");
    expect(soundShownName(sound(0, "closed hat", [], 11))).toBe("Closed hat · orange");
    expect(soundShownName({ ...sound(0, "kick", []), name: "pencil tap" })).toBe("pencil tap");
    expect(colourName(-1)).toBe("sand");
  });

  it("lays the phrases end to end, each starting a moment before its first hit", () => {
    const kick = sound(0, "kick", [[0, 1.0], [0, 1.5], [1, 0.2]]);
    const hat = sound(1, "closed hat", [[0, 1.25]]);

    const line = timeLine([kick, hat]);

    expect(line.hits.map((placed) => [placed.sound.id, placed.hit, Number(placed.seconds.toFixed(2))])).toEqual([
      [0, 0, 0.15],
      [1, 0, 0.4],
      [0, 1, 0.65],
      [0, 2, 1.15],
    ]);
    expect(line.phrases.map(({ start, end }) => [Number(start.toFixed(2)), Number(end.toFixed(2))])).toEqual([
      [0, 1],
      [1, 1.5],
    ]);
    expect(line.length).toBeCloseTo(1.5);
  });

  it("puts hits taught before SAW kept their times first, evenly spaced", () => {
    const line = timeLine([sound(0, "kick", [[null, null], [null, null]]), sound(1, "snare", [[3, 2.0]])]);

    expect(line.hits.map((placed) => placed.sound.id)).toEqual([0, 0, 1]);
    expect(line.phrases).toHaveLength(2);
    expect(timeLine([]).length).toBe(0);
  });

  it("stacks each pad's hits in the order they were heard", () => {
    const stacks = stacksOf([sound(0, "kick", [[0, 0.5], [0, 0.1]]), sound(1, "kick", [[0, 0.3]])], ["kick", "snare"]);

    expect(stacks.get("kick")?.map((placed) => [placed.sound.id, placed.hit])).toEqual([[0, 1], [1, 0], [0, 0]]);
    expect(stacks.get("snare")).toEqual([]);
  });

  it("moves a sound only when it is dropped on another pad", () => {
    expect(dropMoves({ pad: "kick" }, "snare")).toBe(true);
    expect(dropMoves({ pad: "kick" }, "kick")).toBe(false);
    expect(dropMoves(null, "kick")).toBe(false);
    expect(dropMoves({ pad: "kick" }, null)).toBe(false);
  });

  it("opens on Track the first time and then on the view last used", () => {
    expect(teachingViewKept(null)).toBe("Track");
    expect(teachingViewKept("Stacks")).toBe("Stacks");
    expect(teachingViewKept("Spreadsheet")).toBe("Track");
  });

  it("names both of SAW's starting kicks, the chest boom and the lip kick, when nothing is taught", () => {
    expect(NOTHING_TAUGHT).toContain('a low chest "boom" or a short lip kick on the kick');
  });
});
