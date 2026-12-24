import { describe, expect, it } from "vitest";

import { laidOn, nothingPainted, paintedUnder, type OnARow } from "./paintedRows";

const lying = (name: string, pitch: number, startTick: number, endTick: number) => ({ name, pitch, over: { startTick, endTick } });
const names = (found: readonly (OnARow & { name: string })[]) => found.map(({ name }) => name);

describe("what is painted on a row before a note", () => {
  it("is everything on the note's row that overlaps it, in the order it was painted, whatever order it starts in", () => {
    const painted = nothingPainted<OnARow & { name: string }>();
    laidOn(painted, [lying("late", 60, 900, 1_200), lying("long", 60, 0, 2_000), lying("early", 60, 400, 600), lying("other row", 61, 500, 1_000)]);
    expect(names(paintedUnder(painted, 60, { startTick: 500, endTick: 1_000 }))).toEqual(["late", "long", "early"]);
  });

  it("leaves out what only touches it at either end, and rows where nothing is painted", () => {
    const painted = nothingPainted<OnARow & { name: string }>();
    laidOn(painted, [lying("before", 60, 0, 500), lying("after", 60, 1_000, 1_500), lying("inside", 60, 600, 700)]);
    expect(names(paintedUnder(painted, 60, { startTick: 500, endTick: 1_000 }))).toEqual(["inside"]);
    expect(paintedUnder(painted, 62, { startTick: 0, endTick: 2_000 })).toEqual([]);
  });

  it("finds a long note started well before, past shorter ones that ended", () => {
    const painted = nothingPainted<OnARow & { name: string }>();
    laidOn(painted, [lying("held", 60, 0, 10_000), ...Array.from({ length: 50 }, (_, place) => lying(`short ${place}`, 60, place * 100, place * 100 + 50))]);
    expect(names(paintedUnder(painted, 60, { startTick: 9_000, endTick: 9_100 }))).toEqual(["held"]);
  });
});
