import { describe, expect, it } from "vitest";

import { sharingASpot, withoutWordsWhere, type WordSpot } from "./oneWordPerSpot";

const at = (pitch: number, startTick: number, endTick: number): WordSpot => ({ pitch, over: { startTick, endTick } });

describe("which words share a spot with a word of the other kind", () => {
  it("is a word whose note overlaps one of the others' on its row", () => {
    expect(sharingASpot([at(60, 0, 480), at(60, 480, 960), at(62, 0, 480)], [at(60, 240, 720)])).toEqual([true, true, false]);
  });

  it("is not a word whose note only touches another's, lies on another row, or has nothing beside it", () => {
    expect(sharingASpot([at(60, 0, 480), at(61, 0, 480)], [at(60, 480, 960), at(62, 0, 480)])).toEqual([false, false]);
    expect(sharingASpot([at(60, 0, 480)], [])).toEqual([false]);
  });

  it("is not a note with no word, nor a note over one with no word", () => {
    expect(sharingASpot([null, at(60, 0, 480)], [at(60, 0, 480), null])).toEqual([false, true]);
    expect(sharingASpot([at(60, 0, 480)], [null])).toEqual([false]);
  });

  it("leaves out only the words that share a spot, and nothing else of their notes", () => {
    const paints = [{ lyric: "one", outline: 1 }, { lyric: "two", outline: 2 }];
    expect(withoutWordsWhere(paints, [false, true])).toEqual([{ lyric: "one", outline: 1 }, { lyric: null, outline: 2 }]);
  });
});
