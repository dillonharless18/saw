// Seam 3: piano-roll geometry — notes and a viewport in, pixels out.
// Expected values are worked by hand from the viewport below.

import { describe, expect, it } from "vitest";

import { fitViewport, noteRect, type Viewport } from "./geometry";

// 2 bars of 4/4 (7_680 ticks) across 768 px = 0.1 px per tick.
// Pitches 48–71 = 24 rows across 480 px = 20 px per row.
const viewport: Viewport = {
  startTick: 0,
  endTick: 7_680,
  lowPitch: 48,
  highPitch: 71,
  width: 768,
  height: 480,
};

describe("note rectangles", () => {
  it("puts the highest pitch in the top row", () => {
    const note = { pitch: 71, startTick: 0, durationTicks: 960 };

    expect(noteRect(note, viewport)).toEqual({ x: 0, y: 0, width: 96, height: 20 });
  });

  it("puts the lowest pitch in the bottom row, offset by its start", () => {
    const note = { pitch: 48, startTick: 3_840, durationTicks: 480 };

    expect(noteRect(note, viewport)).toEqual({ x: 384, y: 460, width: 48, height: 20 });
  });
});

describe("fitting the view to a clip", () => {
  const size = { width: 800, height: 600 };

  it("frames the loop and the notes' pitch range with two semitones of margin", () => {
    const notes = [
      { pitch: 41, startTick: 0, durationTicks: 3_600 },
      { pitch: 69, startTick: 1_440, durationTicks: 420 },
    ];

    const vp = fitViewport(notes, { startTick: 0, endTick: 7_680 }, size);

    expect(vp).toEqual({ startTick: 0, endTick: 7_680, lowPitch: 39, highPitch: 71, ...size });
  });

  it("shows at least two octaves so a narrow phrase is not drawn huge", () => {
    const notes = [
      { pitch: 60, startTick: 0, durationTicks: 480 },
      { pitch: 62, startTick: 480, durationTicks: 480 },
    ];

    const vp = fitViewport(notes, { startTick: 0, endTick: 3_840 }, size);

    // 58–64 with margin is 7 rows; widened by 17 to 24 rows: 8 below, 9 above.
    expect([vp.lowPitch, vp.highPitch]).toEqual([50, 73]);
  });
});
