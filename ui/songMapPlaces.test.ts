import { describe, expect, it } from "vitest";

import { songShare, songSpan, viewFromBar } from "./songMapPlaces";

const BAR = 1920;
const SONG = 8 * BAR;

describe("where a tick or a span sits on the song map", () => {
  it("gives a tick as its share of the song in percent", () => {
    expect(songShare(2 * BAR, SONG)).toBe(25);
  });

  it("keeps a tick past the song's end at its right edge", () => {
    expect(songShare(10 * BAR, SONG)).toBe(100);
  });

  it("gives a span's left and width in percent", () => {
    expect(songSpan({ startTick: 2 * BAR, endTick: 4 * BAR }, SONG)).toEqual({ left: 25, width: 25 });
  });

  it("cuts a span at the song's end", () => {
    expect(songSpan({ startTick: 6 * BAR, endTick: 12 * BAR }, SONG)).toEqual({ left: 75, width: 25 });
  });

  it("has nothing to draw for a span past the song's end", () => {
    expect(songSpan({ startTick: 9 * BAR, endTick: 10 * BAR }, SONG)).toBeNull();
  });
});

describe("the view a click on the song map asks for", () => {
  it("starts on the bar the clip starts in and keeps the span in view", () => {
    expect(viewFromBar(5 * BAR + 480, { startTick: 0, endTick: 2 * BAR }, BAR)).toEqual({ startTick: 5 * BAR, endTick: 7 * BAR });
  });

  it("asks for nothing while the editor has not said what it shows", () => {
    expect(viewFromBar(5 * BAR, null, BAR)).toBeNull();
  });
});
