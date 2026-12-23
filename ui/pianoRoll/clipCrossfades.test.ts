import { describe, expect, it } from "vitest";

import type { ClipCrossfade, ClipView } from "../bridge";
import {
  clipsWhileCrossfading,
  crossfadeDraggedTo,
  crossfadeDrop,
  crossfadedEdges,
  crossfadesHiddenAround,
  crossfadeSpan,
  crossfadeTyped,
  FADE_IN_WHERE_IT_CROSSFADES,
  fadesDialogEdits,
  NOT_SECONDS,
  NOT_WITH_A_FADE_OUT,
  type JoinedClip,
} from "./clipCrossfades";
import { clipOverBars } from "../testing/fakeBridge";

const BAR = 3_840;
const RATE = 48_000;
const AXIS = { startTick: 0, endTick: 8 * BAR, width: 800 };
const PX_PER_BAR = 100;
const VERSE = 4;
const CHORUS = 5;

const join = (frames: number, longestFrames = 4 * RATE): ClipCrossfade => ({ nextClipId: CHORUS, joinTick: 4 * BAR, heardFrames: frames, longestFrames, rate: RATE, refused: null });
const verse = (frames: number, longestFrames?: number): JoinedClip => ({ id: VERSE, name: "Verse", crossfade: join(frames, longestFrames) });
const placed = (id: number, crossfade: ClipCrossfade | null): ClipView => ({ ...clipOverBars(id, "Take", 1, 4, BAR), kind: "audio", crossfade });

describe("a crossfade at a join", () => {
  it("is centred on the join, half each side, at today's tempo", () => {
    expect(crossfadeSpan(verse(2 * RATE), 120)).toEqual({ startTick: 3.5 * BAR, joinTick: 4 * BAR, endTick: 4.5 * BAR });
    expect(crossfadeSpan(verse(0), 120)).toEqual({ startTick: 4 * BAR, joinTick: 4 * BAR, endTick: 4 * BAR });
  });

  it("widens as its handle is dragged out from the join, twice the drag, in frames of the first clip's file", () => {
    expect(crossfadeDraggedTo(verse(0), PX_PER_BAR / 4, AXIS, 120)).toEqual({ clipId: VERSE, frames: RATE });
    expect(crossfadeDraggedTo(verse(RATE), PX_PER_BAR / 4, AXIS, 120).frames).toBe(2 * RATE);
  });

  it("goes when dragged back to or past the join, and stops at the longest it may be", () => {
    expect(crossfadeDraggedTo(verse(2 * RATE), -PX_PER_BAR, AXIS, 120).frames).toBe(0);
    expect(crossfadeDraggedTo(verse(0, 3 * RATE), 4 * PX_PER_BAR, AXIS, 120).frames).toBe(3 * RATE);
  });

  it("is one crossfadeClips edit when it changed, none when it did not", () => {
    expect(crossfadeDrop(verse(RATE), { frames: 2 * RATE })).toEqual({ type: "crossfadeClips", clipId: VERSE, frames: 2 * RATE });
    expect(crossfadeDrop(verse(RATE), { frames: RATE })).toBeNull();
  });

  it("is shown as dragged while the drag lasts", () => {
    const clips = [placed(VERSE, join(0)), placed(CHORUS, null)];
    expect(clipsWhileCrossfading(clips, { clipId: VERSE, frames: RATE })[0].crossfade?.heardFrames).toBe(RATE);
    expect(clipsWhileCrossfading(clips, null)).toBe(clips);
  });

  it("is hidden while either of its clips is moved, resized or looped", () => {
    const clips = [placed(VERSE, join(RATE)), placed(CHORUS, null), placed(6, { ...join(RATE), nextClipId: 7 })];
    expect(crossfadesHiddenAround(clips, CHORUS).map((clip) => clip.crossfade !== null)).toEqual([false, false, true]);
    expect(crossfadesHiddenAround(clips, VERSE)[0].crossfade).toBeNull();
    expect(crossfadesHiddenAround(clips, null)).toBe(clips);
  });

  it("takes the place of the fade out of the first clip and the fade in of the second", () => {
    const edges = crossfadedEdges([placed(VERSE, join(RATE)), placed(CHORUS, null), placed(6, { ...join(0), nextClipId: 7 })]);
    expect([...edges.ends]).toEqual([VERSE]);
    expect([...edges.starts]).toEqual([CHORUS]);
  });

  it("is typed in seconds, refused when not a number, beside a fade out, or longer than it may be", () => {
    expect(crossfadeTyped("0.5", verse(0), 0)).toEqual({ type: "crossfade", frames: RATE / 2 });
    expect(crossfadeTyped("0", verse(RATE), RATE)).toEqual({ type: "crossfade", frames: 0 });
    expect(crossfadeTyped("soon", verse(0), 0)).toEqual({ type: "refused", why: NOT_SECONDS });
    expect(crossfadeTyped("1", verse(0), RATE)).toEqual({ type: "refused", why: NOT_WITH_A_FADE_OUT });
    expect(crossfadeTyped("5", verse(0), 0)).toEqual({ type: "refused", why: "The crossfade can last at most 4 seconds." });
  });
});

describe("what Fades… sends", () => {
  const faded = (inFrames: number, outFrames: number, crossfadeInFrames = 0) => ({ inFrames, outFrames, rate: RATE, roomFrames: 8 * RATE, crossfadeInFrames, crossfadeOutFrames: 0, soundEndTick: 4 * BAR });
  const withJoin = (crossfade: ClipCrossfade | null, inFrames = 0, outFrames = 0, crossfadeInFrames = 0) => ({ id: VERSE, name: "Verse", startTick: 0, fades: faded(inFrames, outFrames, crossfadeInFrames), crossfade });

  it("sends nothing when nothing changed", () => {
    expect(fadesDialogEdits(withJoin(join(RATE)), "0", "0", "1")).toEqual({ type: "edits", edits: [] });
  });

  it("sends the crossfade first and then the fades, to be one step", () => {
    expect(fadesDialogEdits(withJoin(join(RATE)), "0.5", "0", "2")).toEqual({
      type: "edits",
      edits: [
        { type: "crossfadeClips", clipId: VERSE, frames: 2 * RATE },
        { type: "fadeClip", clipId: VERSE, inFrames: RATE / 2, outFrames: 0 },
      ],
    });
  });

  it("takes a crossfade off before setting the fade out it leaves room for", () => {
    expect(fadesDialogEdits(withJoin(join(RATE)), "0", "0.5", "0")).toEqual({
      type: "edits",
      edits: [
        { type: "crossfadeClips", clipId: VERSE, frames: 0 },
        { type: "fadeClip", clipId: VERSE, inFrames: 0, outFrames: RATE / 2 },
      ],
    });
  });

  it("swapping a fade out for a crossfade sends only the crossfade, which takes the fade out off", () => {
    expect(fadesDialogEdits(withJoin(join(0), 0, RATE), "0", "0", "2")).toEqual({ type: "edits", edits: [{ type: "crossfadeClips", clipId: VERSE, frames: 2 * RATE }] });
  });

  it("refuses a fade in where the clip crossfades in from the one before", () => {
    expect(fadesDialogEdits(withJoin(null, 0, 0, RATE / 2), "1", "0", "0")).toEqual({ type: "refused", why: FADE_IN_WHERE_IT_CROSSFADES });
  });

  it("with no join sends only the fades and leaves the crossfade box unread", () => {
    expect(fadesDialogEdits(withJoin(null), "0.5", "0", "not seconds")).toEqual({ type: "edits", edits: [{ type: "fadeClip", clipId: VERSE, inFrames: RATE / 2, outFrames: 0 }] });
  });

  it("at a join where a crossfade is refused sends only the fades and leaves the crossfade box unread", () => {
    const refusedJoin = { ...join(0), refused: "The clips do not touch." };
    expect(fadesDialogEdits(withJoin(refusedJoin), "0", "0.5", "not seconds")).toEqual({ type: "edits", edits: [{ type: "fadeClip", clipId: VERSE, inFrames: 0, outFrames: RATE / 2 }] });
  });

  it("refuses a crossfade not typed in seconds", () => {
    expect(fadesDialogEdits(withJoin(join(RATE)), "0", "0", "not seconds")).toEqual({ type: "refused", why: NOT_SECONDS });
  });

  it("refuses fades not typed in seconds before reading the crossfade", () => {
    const edits = fadesDialogEdits(withJoin(join(RATE)), "not seconds", "0", "also not seconds");
    expect(edits.type === "refused" && edits.why).toBe("Type each fade in seconds, 0 or more.");
  });
});
