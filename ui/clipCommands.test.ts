import { describe, expect, it } from "vitest";

import { splitAtThePlayhead } from "./clipCommands";

const BAR = 3_840;
const VERSE = 4;

describe("a split at the playhead", () => {
  it("is at the bar line at or before the playhead", () => {
    expect(splitAtThePlayhead(VERSE, 8 * BAR, BAR)).toEqual({ type: "splitClip", clipId: VERSE, bar: 9 });
    expect(splitAtThePlayhead(VERSE, 8 * BAR + 1, BAR)).toEqual({ type: "splitClip", clipId: VERSE, bar: 9 });
    expect(splitAtThePlayhead(VERSE, 9 * BAR - 1, BAR)).toEqual({ type: "splitClip", clipId: VERSE, bar: 9 });
  });

  it("is at bar 1 with the playhead at the start, for the core to refuse", () => {
    expect(splitAtThePlayhead(VERSE, 0, BAR)).toEqual({ type: "splitClip", clipId: VERSE, bar: 1 });
  });
});
