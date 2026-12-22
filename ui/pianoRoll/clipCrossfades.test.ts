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

const join = (frames: number, longestFrames = 4 * RATE): ClipCrossfade => ({ nextClipId: CHORUS, joinTick: 4 * BAR, frames, longestFrames, rate: RATE, refused: null });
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
    expect(clipsWhileCrossfading(clips, { clipId: VERSE, frames: RATE })[0].crossfade?.frames).toBe(RATE);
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
