// Seam: piano-roll editing rules — where a click lands and how far a drag goes.
// Values are worked by hand in ticks (PPQ 960: a 1/16 grid step is 240 ticks).

import { describe, expect, it } from "vitest";

import { moveDelta, resizeDelta, snapDown } from "./editing";

const SIXTEENTH = 240;

describe("snapping a click to the grid", () => {
  it("lands at the start of the grid step the click falls in", () => {
    expect(snapDown(1_000, SIXTEENTH)).toBe(960);
    expect(snapDown(959, SIXTEENTH)).toBe(720);
    expect(snapDown(0, SIXTEENTH)).toBe(0);
  });
});

describe("dragging notes to move them", () => {
  // The visible area: 2 bars, pitches 48–71.
  const bounds = { startTick: 0, endTick: 7_680, lowPitch: 48, highPitch: 71 };
  const selected = [
    { pitch: 60, startTick: 960, durationTicks: 240 },
    { pitch: 64, startTick: 1_920, durationTicks: 240 },
  ];

  it("moves by whole grid steps and whole semitones", () => {
    // 350 ticks right rounds to one step (240); up two rows.
    const from = { tick: 1_000, pitch: 60 };
    const to = { tick: 1_350, pitch: 62 };

    expect(moveDelta(selected, from, to, SIXTEENTH, bounds)).toEqual({ deltaTicks: 240, deltaPitch: 2 });
  });

  it("stops at the edges of the view so no note leaves it", () => {
    // Far left and far up: the first note stops at tick 0, the top note at 71.
    const from = { tick: 1_000, pitch: 60 };
    const to = { tick: -5_000, pitch: 90 };

    expect(moveDelta(selected, from, to, SIXTEENTH, bounds)).toEqual({ deltaTicks: -960, deltaPitch: 7 });
  });

  it("keeps every note starting inside the view when dragged far right and down", () => {
    // The last note starts at 1_920; the latest grid start inside the view is 7_440.
    const from = { tick: 1_000, pitch: 60 };
    const to = { tick: 20_000, pitch: 0 };

    expect(moveDelta(selected, from, to, SIXTEENTH, bounds)).toEqual({ deltaTicks: 5_520, deltaPitch: -12 });
  });
});

describe("dragging a note's end to resize", () => {
  const selected = [
    { pitch: 60, startTick: 0, durationTicks: 480 },
    { pitch: 64, startTick: 960, durationTicks: 960 },
  ];

  it("changes every selected length by the same whole grid steps", () => {
    // 500 ticks right rounds to 2 steps; 100 left rounds to none.
    expect(resizeDelta(selected, 480, 980, SIXTEENTH)).toBe(480);
    expect(resizeDelta(selected, 480, 380, SIXTEENTH)).toBe(0);
  });

  it("stops shrinking when the shortest note is one grid step long", () => {
    // The 480-tick note can lose one 240 step and no more.
    expect(resizeDelta(selected, 480, -2_000, SIXTEENTH)).toBe(-240);
  });

  it("never grows a note already shorter than a grid step when shrinking", () => {
    const short = [{ pitch: 60, startTick: 0, durationTicks: 100 }];

    expect(resizeDelta(short, 100, -500, SIXTEENTH)).toBe(0);
  });
});
