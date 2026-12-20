import { describe, expect, it } from "vitest";

import { barsAtFirst, barsTyped } from "./patternBars";

const BAR = 3840;

describe("the bars the Pattern box starts with", () => {
  it("are the playhead's bar and three after it, cut at the song's end", () => {
    expect(barsAtFirst(0, BAR, 16)).toEqual({ startBar: 1, endBar: 4 });
    expect(barsAtFirst(5 * BAR + 10, BAR, 16)).toEqual({ startBar: 6, endBar: 9 });
    expect(barsAtFirst(14 * BAR, BAR, 16)).toEqual({ startBar: 15, endBar: 16 });
    expect(barsAtFirst(40 * BAR, BAR, 16)).toEqual({ startBar: 16, endBar: 16 });
  });
});

describe("the bars typed in the Pattern box", () => {
  it("are a range of whole bars inside the song", () => {
    expect(barsTyped("2", "5", 8)).toEqual({ startBar: 2, endBar: 5 });
    expect(barsTyped(" 3 ", "3", 8)).toEqual({ startBar: 3, endBar: 3 });
  });

  it("are nothing when they aren't", () => {
    for (const [from, to] of [
      ["0", "2"],
      ["3", "2"],
      ["1", "9"],
      ["", "2"],
      ["1.5", "2"],
      ["-1", "2"],
    ]) {
      expect(barsTyped(from, to, 8)).toBeNull();
    }
  });
});
