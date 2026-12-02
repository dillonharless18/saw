import { describe, expect, it } from "vitest";

import { clipOverBars } from "../testing/fakeBridge";
import { clipsWhileResizing, resizeDrop, resizedEnd } from "./clipResize";

const BAR = 3_840;
const BEAT = BAR / 4;
const LENGTH = 16 * BAR;
const PX_PER_BAR = 50;
const fittedView = { startTick: 0, endTick: LENGTH, width: 16 * PX_PER_BAR };

const verse = clipOverBars(1, "Verse", 1, 4, BAR);
const chorus = clipOverBars(2, "Chorus", 9, 4, BAR);
const pastTheEnd = { ...clipOverBars(4, "Outro", 15, 4, BAR), endTick: LENGTH };
const offTheBarLine = { ...clipOverBars(3, "Pickup", 9, 1, BAR), startTick: 8 * BAR + BEAT, endTick: 9 * BAR + BEAT };

const endAfter = (clip: typeof verse, travelPx: number) => resizedEnd(clip, travelPx, fittedView, BAR, LENGTH);

describe("where a dragged clip end lands", () => {
  it("snaps to the nearest bar line, later or earlier", () => {
    expect(endAfter(verse, 1.6 * PX_PER_BAR)).toBe(6 * BAR);
    expect(endAfter(verse, -1.4 * PX_PER_BAR)).toBe(3 * BAR);
    expect(endAfter(verse, 0.3 * PX_PER_BAR)).toBe(4 * BAR);
  });

  it("keeps at least the clip's first bar", () => {
    expect(endAfter(verse, -10 * PX_PER_BAR)).toBe(BAR);
    expect(endAfter(offTheBarLine, -3 * PX_PER_BAR)).toBe(9 * BAR);
  });

  it("stops at the project's end", () => {
    expect(endAfter(chorus, 20 * PX_PER_BAR)).toBe(LENGTH);
  });

  it("starts from the end drawn, cut at the project's end, for a clip that reaches past it", () => {
    expect(endAfter(pastTheEnd, 2 * PX_PER_BAR)).toBe(LENGTH);
    expect(endAfter(pastTheEnd, -PX_PER_BAR)).toBe(15 * BAR);
  });

  it("snaps an off-bar end to a bar line", () => {
    expect(endAfter(offTheBarLine, 0.4 * PX_PER_BAR)).toBe(10 * BAR);
  });
});

describe("what letting go of a clip end sends", () => {
  it("is one resize to the new end", () => {
    expect(resizeDrop(verse, 6 * BAR)).toEqual({ type: "resizeClip", clipId: verse.id, endTick: 6 * BAR });
  });

  it("is nothing where the clip already ends", () => {
    expect(resizeDrop(verse, 4 * BAR)).toBeNull();
  });

  it("is nothing at the project's end for a clip that reaches past it, so its notes there are not hidden", () => {
    expect(resizeDrop(pastTheEnd, LENGTH)).toBeNull();
    expect(resizeDrop(pastTheEnd, 15 * BAR)).toEqual({ type: "resizeClip", clipId: pastTheEnd.id, endTick: 15 * BAR });
  });
});

describe("the clips drawn while an end is dragged", () => {
  it("draws the dragged clip to its new end and the others as they are", () => {
    expect(clipsWhileResizing([verse, chorus], { clipId: verse.id, endTick: 2 * BAR })).toEqual([
      { ...verse, lengthTicks: 2 * BAR, endTick: 2 * BAR },
      chorus,
    ]);
  });

  it("draws the clips as they are with no drag", () => {
    const clips = [verse, chorus];
    expect(clipsWhileResizing(clips, null)).toBe(clips);
  });
});
