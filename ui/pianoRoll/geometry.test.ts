// Seam 3: piano-roll geometry — notes and a viewport in, pixels out.
// Expected values are worked by hand from the viewport below.

import { describe, expect, it } from "vitest";

import {
  fitViewport,
  hitTest,
  notesInBox,
  noteRect,
  pointToCell,
  stablePitchRange,
  type Viewport,
} from "./geometry";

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

describe("points back to musical time and pitch", () => {
  it("finds the tick and the pitch row under a point", () => {
    // x 384 px = tick 3_840; y 45 px is in the third row from the top (69).
    expect(pointToCell({ x: 384, y: 45 }, viewport)).toEqual({ tick: 3_840, pitch: 69 });
    expect(pointToCell({ x: 0, y: 0 }, viewport)).toEqual({ tick: 0, pitch: 71 });
    expect(pointToCell({ x: 767.9, y: 479.9 }, viewport)).toEqual({ tick: 7_679, pitch: 48 });
  });
});

describe("hit-testing notes", () => {
  // A quarter note at 69 spans x 0–96, y 40–60.
  const quarter = { pitch: 69, startTick: 0, durationTicks: 960 };

  it("grabs a note's body, or its right edge for resizing", () => {
    expect(hitTest([quarter], { x: 10, y: 50 }, viewport)).toEqual({ note: quarter, part: "body" });
    // The resize handle is the last 6 px.
    expect(hitTest([quarter], { x: 91, y: 50 }, viewport)).toEqual({ note: quarter, part: "end" });
    expect(hitTest([quarter], { x: 89, y: 50 }, viewport)).toEqual({ note: quarter, part: "body" });
  });

  it("misses empty grid, including the row above and the space after", () => {
    expect(hitTest([quarter], { x: 10, y: 39 }, viewport)).toBeNull();
    expect(hitTest([quarter], { x: 97, y: 50 }, viewport)).toBeNull();
  });

  it("picks the note drawn on top where two overlap", () => {
    const later = { pitch: 69, startTick: 480, durationTicks: 960 };

    expect(hitTest([quarter, later], { x: 60, y: 50 }, viewport)?.note).toBe(later);
  });

  it("keeps most of a tiny note grabbable by its body", () => {
    // A 32nd note is 12 px wide: the handle shrinks to a third of it.
    const tiny = { pitch: 69, startTick: 0, durationTicks: 120 };

    expect(hitTest([tiny], { x: 7, y: 50 }, viewport)?.part).toBe("body");
    expect(hitTest([tiny], { x: 9, y: 50 }, viewport)?.part).toBe("end");
  });
});

describe("box selection", () => {
  const notes = [
    { pitch: 69, startTick: 0, durationTicks: 960 }, // x 0–96, y 40–60
    { pitch: 60, startTick: 1_920, durationTicks: 480 }, // x 192–240, y 220–240
    { pitch: 50, startTick: 5_760, durationTicks: 480 }, // x 576–624, y 420–440
  ];

  it("selects every note the box touches, dragged in any direction", () => {
    const forwards = notesInBox(notes, { x: 50, y: 30 }, { x: 200, y: 230 }, viewport);
    const backwards = notesInBox(notes, { x: 200, y: 230 }, { x: 50, y: 30 }, viewport);

    expect(forwards).toEqual([notes[0], notes[1]]);
    expect(backwards).toEqual(forwards);
  });

  it("selects nothing when the box only covers empty grid", () => {
    expect(notesInBox(notes, { x: 300, y: 0 }, { x: 500, y: 400 }, viewport)).toEqual([]);
  });
});

describe("keeping the rows still while editing", () => {
  const shown = { lowPitch: 48, highPitch: 71 };

  it("keeps the shown pitch range while every note still fits in it", () => {
    // Fitting these afresh would give 50–73; the rows must not jump.
    const notes = [
      { pitch: 60, startTick: 0, durationTicks: 480 },
      { pitch: 62, startTick: 480, durationTicks: 480 },
    ];

    expect(stablePitchRange(shown, notes)).toEqual(shown);
  });

  it("widens just enough, with margin, when a note lands outside it", () => {
    const notes = [{ pitch: 75, startTick: 0, durationTicks: 480 }];

    expect(stablePitchRange(shown, notes)).toEqual({ lowPitch: 48, highPitch: 77 });
  });

  it("fits the notes when nothing is shown yet", () => {
    const notes = [
      { pitch: 41, startTick: 0, durationTicks: 480 },
      { pitch: 69, startTick: 0, durationTicks: 480 },
    ];

    expect(stablePitchRange(null, notes)).toEqual({ lowPitch: 39, highPitch: 71 });
  });
});
