import { describe, expect, it } from "vitest";

import { dropLineAt, gapUnder, oneStepFrom, placeForGap, withTrackAt } from "./trackOrder";

const tracks = [{ id: 1 }, { id: 2 }, { id: 3 }, { id: 4 }];
const ids = (list: readonly { id: number }[]) => list.map((t) => t.id);

describe("the order of the tracks", () => {
  it("puts a track in the place asked, the others closing up around it", () => {
    expect(ids(withTrackAt(tracks, 4, 0))).toEqual([4, 1, 2, 3]);
    expect(ids(withTrackAt(tracks, 1, 3))).toEqual([2, 3, 4, 1]);
    expect(ids(withTrackAt(tracks, 2, 2))).toEqual([1, 3, 2, 4]);
    expect(ids(withTrackAt(tracks, 9, 0))).toEqual([1, 2, 3, 4]);
  });

  it("finds the gap under the pointer from the middles of the rows", () => {
    const middles = [10, 30, 50, 70];
    expect(gapUnder(0, middles)).toBe(0);
    expect(gapUnder(29, middles)).toBe(1);
    expect(gapUnder(31, middles)).toBe(2);
    expect(gapUnder(500, middles)).toBe(4);
  });

  it("reads a gap as the place the dragged track takes, or none on either side of where it is", () => {
    expect(placeForGap(0, 2)).toBe(0);
    expect(placeForGap(4, 2)).toBe(3);
    expect(placeForGap(2, 2)).toBeNull();
    expect(placeForGap(3, 2)).toBeNull();
    expect(placeForGap(4, 0)).toBe(3);
  });

  it("draws the line above the row a gap comes before, or below the last row, and none where nothing would move", () => {
    const lines = (from: number, gap: number) => [0, 1, 2, 3].map((index) => dropLineAt(index, { from, gap }, 4));
    expect(lines(2, 0)).toEqual(["above", null, null, null]);
    expect(lines(0, 4)).toEqual([null, null, null, "below"]);
    expect(lines(1, 3)).toEqual([null, null, null, "above"]);
    expect(lines(1, 2)).toEqual([null, null, null, null]);
    expect(dropLineAt(0, null, 4)).toBeNull();
  });

  it("moves one place up or down, and nowhere past either end", () => {
    expect(oneStepFrom(2, -1, 4)).toBe(1);
    expect(oneStepFrom(2, 1, 4)).toBe(3);
    expect(oneStepFrom(0, -1, 4)).toBeNull();
    expect(oneStepFrom(3, 1, 4)).toBeNull();
  });
});
