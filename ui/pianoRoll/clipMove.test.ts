import { describe, expect, it } from "vitest";

import { clipOverBars } from "../testing/fakeBridge";
import { barsTravelled, clipDrop, clipNudge, clipsWhileMoving, movedStart } from "./clipMove";

const BAR = 3_840;
const BEAT = BAR / 4;
const LENGTH_BARS = 16;
const LENGTH = LENGTH_BARS * BAR;
const PX_PER_BAR = 50;
const fittedView = { startTick: 0, endTick: LENGTH, width: 16 * PX_PER_BAR };

const verse = clipOverBars(1, "Verse", 1, 4, BAR);
const chorus = clipOverBars(2, "Chorus", 9, 4, BAR);
const clips = [verse, chorus];
const fill = clipOverBars(4, "Fill", 6, 1, BAR);
const offTheBarLine = { ...clipOverBars(3, "Pickup", 9, 1, BAR), startTick: 8 * BAR + BEAT, endTick: 9 * BAR + BEAT };

const moveOf = (clip: typeof chorus, startTick: number) => ({ type: "moveClip", clipId: clip.id, startTick });

describe("how far a clip drag has gone", () => {
  it("counts whole bars, to the nearest", () => {
    expect(barsTravelled(-4 * PX_PER_BAR, fittedView, BAR)).toBe(-4);
    expect(barsTravelled(2.4 * PX_PER_BAR, fittedView, BAR)).toBe(2);
    expect(barsTravelled(2.6 * PX_PER_BAR, fittedView, BAR)).toBe(3);
    expect(barsTravelled(0.4 * PX_PER_BAR, fittedView, BAR)).toBe(0);
  });

  it("counts bars at the view's zoom", () => {
    const barsOneToFour = { startTick: 0, endTick: 4 * BAR, width: 800 };

    expect(barsTravelled(200, barsOneToFour, BAR)).toBe(1);
  });
});

describe("where a dragged clip starts", () => {
  it("is whole bars from where it started", () => {
    expect(movedStart(chorus, -4, BAR, LENGTH)).toBe(4 * BAR);
  });

  it("keeps a clip off the bar line off it by as much", () => {
    expect(movedStart(offTheBarLine, -4, BAR, LENGTH)).toBe(4 * BAR + BEAT);
  });

  it("is held at bar 1", () => {
    expect(movedStart(chorus, -20, BAR, LENGTH)).toBe(0);
    expect(movedStart(offTheBarLine, -20, BAR, LENGTH)).toBe(BEAT);
  });

  it("is held at the project's last bar, the clip reaching past the end", () => {
    expect(movedStart(chorus, 20, BAR, LENGTH)).toBe(15 * BAR);
    expect(movedStart(offTheBarLine, 20, BAR, LENGTH)).toBe(15 * BAR + BEAT);
  });
});

describe("what a clip dropped means", () => {
  it("is a move into empty bars", () => {
    expect(clipDrop(chorus, 4 * BAR)).toEqual(moveOf(chorus, 4 * BAR));
  });

  it("is nothing on its own bars", () => {
    expect(clipDrop(chorus, chorus.startTick)).toBeNull();
  });

  it("is a move over another clip's end, all of it, inside it or over its start: the core cuts each", () => {
    expect(clipDrop(chorus, 3 * BAR)).toEqual(moveOf(chorus, 3 * BAR));
    expect(clipDrop(chorus, 0)).toEqual(moveOf(chorus, 0));
    expect(clipDrop(fill, 9 * BAR)).toEqual(moveOf(fill, 9 * BAR));
    expect(clipDrop(fill, 8 * BAR)).toEqual(moveOf(fill, 8 * BAR));
    expect(clipDrop(verse, 5 * BAR)).toEqual(moveOf(verse, 5 * BAR));
  });
});

describe("the clips drawn while one moves", () => {
  it("draw the moving clip at its new start and leave the rest", () => {
    expect(clipsWhileMoving(clips, { clipId: chorus.id, startTick: 4 * BAR })).toEqual([
      verse,
      { ...chorus, startTick: 4 * BAR, endTick: 8 * BAR, loopEndTick: 8 * BAR },
    ]);
  });

  it("carry a moving audio clip's reach along with it", () => {
    const take = { ...chorus, kind: "audio" as const, audioReachTick: 14 * BAR };
    const [moved] = clipsWhileMoving([take], { clipId: take.id, startTick: 4 * BAR });
    expect(moved.audioReachTick).toBe(10 * BAR);
  });

  it("carry a moving audio clip's fade out along with it", () => {
    const fades = { inFrames: 0, outFrames: 48_000, rate: 48_000, roomFrames: 96_000, crossfadeInFrames: 0, crossfadeOutFrames: 0, soundEndTick: 12 * BAR };
    const take = { ...chorus, kind: "audio" as const, fades };
    const [moved] = clipsWhileMoving([take], { clipId: take.id, startTick: 4 * BAR });
    expect(moved.fades).toEqual({ ...fades, soundEndTick: 8 * BAR });
  });

  it("are the clips as they are when none moves", () => {
    expect(clipsWhileMoving(clips, null)).toBe(clips);
  });
});

describe("what an arrow nudge of a clip means", () => {
  const sixteenBars = { ticksPerBar: BAR, lengthTicks: LENGTH, lengthBars: LENGTH_BARS };
  const atBar = (bar: number) => clipOverBars(5, "Hook", bar, 2, BAR);
  const held = (why: string) => ({ type: "held", why });

  it("is a move a whole bar later or earlier", () => {
    expect(clipNudge(atBar(5), 1, sixteenBars)).toEqual(moveOf(atBar(5), 5 * BAR));
    expect(clipNudge(atBar(5), -1, sixteenBars)).toEqual(moveOf(atBar(5), 3 * BAR));
  });

  it("keeps a clip off the bar line off it by as much", () => {
    expect(clipNudge(offTheBarLine, -1, sixteenBars)).toEqual(moveOf(offTheBarLine, 7 * BAR + BEAT));
  });

  it("is a move over another clip too: the core cuts it", () => {
    expect(clipNudge(fill, 1, sixteenBars)).toEqual(moveOf(fill, 6 * BAR));
  });

  it("is held, saying why, where the clip would start before bar 1", () => {
    const words = held("it starts in bar 1, so it cannot move a bar earlier.");
    expect(clipNudge(atBar(1), -1, sixteenBars)).toEqual(words);
    expect(clipNudge({ ...atBar(1), startTick: BEAT }, -1, sixteenBars)).toEqual(words);
  });

  it("is held, saying why, where the clip would start past the project's end", () => {
    expect(clipNudge(atBar(16), 1, sixteenBars)).toEqual(held("the project is 16 bars long, so a clip cannot start at bar 17."));
  });
});
