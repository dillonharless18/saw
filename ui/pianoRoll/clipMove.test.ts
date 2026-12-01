import { describe, expect, it } from "vitest";

import { clipOverBars } from "../testing/fakeBridge";
import { barsTravelled, clipDrop, clipsWhileMoving, landsOnClipsWords, movedStart } from "./clipMove";

const BAR = 3_840;
const BEAT = BAR / 4;
const LENGTH = 16 * BAR;
const PX_PER_BAR = 50;
const fittedView = { startTick: 0, endTick: LENGTH, width: 16 * PX_PER_BAR };

const verse = clipOverBars(1, "Verse", 1, 4, BAR);
const chorus = clipOverBars(2, "Chorus", 9, 4, BAR);
const clips = [verse, chorus];
const fill = clipOverBars(4, "Fill", 6, 1, BAR);
const offTheBarLine = { ...clipOverBars(3, "Pickup", 9, 1, BAR), startTick: 8 * BAR + BEAT, endTick: 9 * BAR + BEAT };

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
    expect(clipDrop(chorus, 4 * BAR, clips)).toEqual({ kind: "move", command: { type: "moveClip", clipId: chorus.id, startTick: 4 * BAR } });
  });

  it("is nothing on its own bars", () => {
    expect(clipDrop(chorus, chorus.startTick, clips)).toEqual({ kind: "stay" });
  });

  it("is a move over the end of another clip, which the core cuts", () => {
    expect(clipDrop(chorus, 3 * BAR, clips)).toEqual({ kind: "move", command: { type: "moveClip", clipId: chorus.id, startTick: 3 * BAR } });
  });

  it("is a move over all of another clip, which the core takes out", () => {
    expect(clipDrop(chorus, 0, clips)).toEqual({ kind: "move", command: { type: "moveClip", clipId: chorus.id, startTick: 0 } });
  });

  it("is a move landing inside another clip, which the core splits around it", () => {
    expect(clipDrop(fill, 9 * BAR, [...clips, fill])).toEqual({ kind: "move", command: { type: "moveClip", clipId: fill.id, startTick: 9 * BAR } });
  });

  it("is held back where it starts where another clip starts and ends inside it", () => {
    expect(clipDrop(fill, 8 * BAR, [...clips, fill])).toEqual({ kind: "landsOnClips", on: [chorus] });
  });

  it("is held back where it would cover the start of another clip, naming only the clips it cannot cut", () => {
    expect(clipDrop(verse, 5 * BAR, [...clips, fill])).toEqual({ kind: "landsOnClips", on: [chorus] });
  });

  it("judges a clip reaching past the project's end by all its bars, as the core does", () => {
    const outro = { ...clipOverBars(5, "Outro", 13, 8, BAR), endTick: LENGTH };

    expect(clipDrop(verse, 12 * BAR, [verse, outro])).toEqual({ kind: "landsOnClips", on: [outro] });
  });

  it("may overlap the bars it leaves", () => {
    expect(clipDrop(chorus, 10 * BAR, clips)).toEqual({ kind: "move", command: { type: "moveClip", clipId: chorus.id, startTick: 10 * BAR } });
  });

  it("may touch the clip before it", () => {
    expect(clipDrop(chorus, verse.endTick, clips).kind).toBe("move");
  });
});

describe("why a drop on other clips is held back", () => {
  it("names the clip and its bars, and says where a clip can go", () => {
    expect(landsOnClipsWords([verse], BAR)).toBe(
      'it would cover the start of the clip "Verse" (bars 1 to 4). ' +
        "A moved clip can cover the end of another clip, or all of it, land inside it, or go into bars with no clip.",
    );
  });

  it("names each of several clips", () => {
    expect(landsOnClipsWords([verse, fill], BAR)).toBe(
      'it would cover the start of the clips "Verse" (bars 1 to 4) and "Fill" (bar 6). ' +
        "A moved clip can cover the end of another clip, or all of it, land inside it, or go into bars with no clip.",
    );
  });
});

describe("the clips drawn while one moves", () => {
  it("draw the moving clip at its new start and leave the rest", () => {
    expect(clipsWhileMoving(clips, { clipId: chorus.id, startTick: 4 * BAR })).toEqual([
      verse,
      { ...chorus, startTick: 4 * BAR, endTick: 8 * BAR },
    ]);
  });

  it("are the clips as they are when none moves", () => {
    expect(clipsWhileMoving(clips, null)).toBe(clips);
  });
});
