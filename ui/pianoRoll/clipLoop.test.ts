import { describe, expect, it } from "vitest";

import type { ClipView } from "../bridge";
import { clipsWhileLooping, loopDrop, loopedTo, loopRoom, loopStoppedNotice, repeatNotice, repeatsReachedBy } from "./clipLoop";

const BAR = 3_840;
const PX_PER_BAR = 100;
const axis = { startTick: 0, endTick: 16 * BAR, width: 16 * PX_PER_BAR };

const clip = (id: number, name: string, firstBar: number, bars: number, loopedToBar?: number): ClipView => {
  const startTick = (firstBar - 1) * BAR;
  const endTick = startTick + bars * BAR;
  return { id, name, startTick, lengthTicks: bars * BAR, endTick, offsetTicks: 0, loopEndTick: loopedToBar ? loopedToBar * BAR : endTick, kind: "midi", waveform: null, audioReachTick: null, fades: null, crossfade: null };
};

const beat = clip(1, "Beat", 1, 1);
const chorus = clip(2, "Chorus", 9, 4);
const room = loopRoom(beat, [beat, chorus], 16 * BAR);

describe("the room a loop has", () => {
  it("runs to the next clip's start, naming it, or to the project's end", () => {
    expect(room).toEqual({ endTick: 8 * BAR, stoppedBy: "Chorus" });
    expect(loopRoom(chorus, [beat, chorus], 16 * BAR)).toEqual({ endTick: 16 * BAR, stoppedBy: null });
  });
});

describe("where a dragged loop corner ends", () => {
  it("snaps to the nearest bar line", () => {
    expect(loopedTo(beat, 3.6 * PX_PER_BAR, axis, BAR, room)).toEqual({ clipId: 1, loopEndTick: 5 * BAR, stoppedBy: null });
  });

  it("stops at the next clip's start, saying which clip stopped it", () => {
    expect(loopedTo(beat, 12 * PX_PER_BAR, axis, BAR, room)).toEqual({ clipId: 1, loopEndTick: 8 * BAR, stoppedBy: "Chorus" });
  });

  it("goes no earlier than the clip's own end, which stops the loop", () => {
    expect(loopedTo(clip(1, "Beat", 1, 1, 6), -3 * PX_PER_BAR, axis, BAR, room)).toEqual({ clipId: 1, loopEndTick: BAR, stoppedBy: null });
  });
});

describe("letting go of the loop corner", () => {
  it("sends one loop to where it ends, or nothing where the loop already ends", () => {
    expect(loopDrop(beat, { loopEndTick: 8 * BAR })).toEqual({ type: "loopClip", clipId: 1, endTick: 8 * BAR });
    expect(loopDrop(beat, { loopEndTick: BAR })).toBeNull();
    expect(loopDrop(clip(1, "Beat", 1, 1, 6), { loopEndTick: BAR })).toEqual({ type: "loopClip", clipId: 1, endTick: BAR });
  });

  it("draws the loop where it would end while dragged", () => {
    expect(clipsWhileLooping([beat, chorus], { clipId: 1, loopEndTick: 4 * BAR, stoppedBy: null })).toEqual([{ ...beat, loopEndTick: 4 * BAR }, chorus]);
  });

  it("leaves an audio clip's fades undrawn while dragged, until the engine says where its sound stops", () => {
    const take = { ...beat, kind: "audio" as const, fades: { inFrames: 48_000, outFrames: 48_000, rate: 48_000, roomFrames: 96_000, crossfadeInFrames: 0, crossfadeOutFrames: 0, soundEndTick: 2 * BAR } };
    expect(clipsWhileLooping([take], { clipId: 1, loopEndTick: 4 * BAR, stoppedBy: null })[0].fades).toBeNull();
  });

  it("says so when the next clip stopped it", () => {
    expect(loopStoppedNotice(beat, { clipId: 1, loopEndTick: 8 * BAR, stoppedBy: "Chorus" }, BAR)).toBe("“Beat” loops to bar 8, where “Chorus” starts.");
    expect(loopStoppedNotice(beat, { clipId: 1, loopEndTick: 5 * BAR, stoppedBy: null }, BAR)).toBeNull();
  });
});

describe("repeats", () => {
  const looped = clip(1, "Beat", 1, 2, 8);

  it("are reached by any span that only touches them partly, never by one beside them", () => {
    expect(repeatsReachedBy({ startTick: BAR, endTick: 3 * BAR }, [looped, chorus])).toEqual({ clip: looped, repeats: { startTick: 2 * BAR, endTick: 8 * BAR } });
    expect(repeatsReachedBy({ startTick: 0, endTick: 2 * BAR }, [looped, chorus])).toBeUndefined();
    expect(repeatsReachedBy({ startTick: 8 * BAR, endTick: 9 * BAR }, [looped, chorus])).toBeUndefined();
  });

  it("are named in a notice by their bars and the bars they repeat", () => {
    expect(repeatNotice({ clip: looped, repeats: { startTick: 2 * BAR, endTick: 8 * BAR } }, BAR)).toBe("Bars 3 to 8 repeat bars 1 to 2 of “Beat”: change bars 1 to 2 to change every repeat, or unloop it first.");
  });
});
