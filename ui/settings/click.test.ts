import { describe, expect, it } from "vitest";

import { CLICK_AS_BUILT, CLICK_PITCHES, clickAfter, clickAskedInWords } from "./click";

const NOTHING_ASKED = { volume: null, semitones: null, lengthMs: null };

describe("the click's sound", () => {
  it("changes only the parts asked for", () => {
    expect(clickAfter({ volume: 40, semitones: -3, lengthMs: 60 }, { ...NOTHING_ASKED, volume: 0 })).toEqual({ volume: 0, semitones: -3, lengthMs: 60 });
    expect(clickAfter(CLICK_AS_BUILT, { volume: 20, semitones: 12, lengthMs: 10 })).toEqual({ volume: 20, semitones: 12, lengthMs: 10 });
    expect(clickAfter(CLICK_AS_BUILT, NOTHING_ASKED)).toEqual(CLICK_AS_BUILT);
  });

  it("tells Claude what was set, and nothing when nothing was asked", () => {
    expect(clickAskedInWords({ ...NOTHING_ASKED, volume: 40, semitones: 3 })).toBe(
      "The metronome's click is set to volume 40%, pitch +3 semitones, kept for SAW as a whole and not an undo step",
    );
    expect(clickAskedInWords({ ...NOTHING_ASKED, semitones: -2, lengthMs: 60 })).toBe(
      "The metronome's click is set to pitch -2 semitones, length 60 ms, kept for SAW as a whole and not an undo step",
    );
    expect(clickAskedInWords(NOTHING_ASKED)).toBeNull();
  });

  it("offers Claude every pitch from -12 to 12 semitones", () => {
    expect(CLICK_PITCHES).toHaveLength(25);
    expect([CLICK_PITCHES[0], CLICK_PITCHES[12], CLICK_PITCHES[24]]).toEqual(["-12", "0", "12"]);
  });
});
