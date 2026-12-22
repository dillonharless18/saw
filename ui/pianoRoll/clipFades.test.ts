import { describe, expect, it } from "vitest";

import { clipsWhileFading, fadeCurve, fadeDraggedTo, fadeDrop, fadesTyped, fadeSpans, type FadedClip } from "./clipFades";
import { clipOverBars } from "../testing/fakeBridge";

const BAR = 3_840;
const RATE = 48_000;
const AT_120_BPM_A_BAR_IS_TWO_SECONDS = 2 * RATE;
const AXIS = { startTick: 0, endTick: 8 * BAR, width: 800 };
const PX_PER_BAR = 100;

const take = (inFrames: number, outFrames: number, roomFrames = 8 * RATE): FadedClip => ({
  id: 4,
  name: "Take",
  startTick: BAR,
  fades: { inFrames, outFrames, rate: RATE, roomFrames, crossfadeInFrames: 0, crossfadeOutFrames: 0, soundEndTick: 5 * BAR },
});

describe("a clip's fades", () => {
  it("are placed from its start and from where its sound stops, at today's tempo", () => {
    expect(fadeSpans(take(RATE, 2 * RATE), 120)).toEqual({ startTick: BAR, inEndTick: 1.5 * BAR, outStartTick: 4 * BAR, soundEndTick: 5 * BAR });
    expect(fadeSpans(take(RATE, 0), 60).inEndTick).toBe(1.25 * BAR);
  });

  it("are drawn as they play when the project ends before the clip does, the fade out shortened first", () => {
    const cutShort = { ...take(3 * RATE, 3 * RATE), fades: { ...take(3 * RATE, 3 * RATE).fades, soundEndTick: 2 * BAR } };
    expect(fadeSpans(cutShort, 120)).toEqual({ startTick: BAR, inEndTick: 2 * BAR, outStartTick: 2 * BAR, soundEndTick: 2 * BAR });
    expect(fadeDraggedTo(cutShort, "in", 8 * PX_PER_BAR, AXIS, 120).fades.inFrames).toBe(AT_120_BPM_A_BAR_IS_TWO_SECONDS);
  });

  it("lengthen as a handle is dragged inwards, in frames of the clip's file", () => {
    expect(fadeDraggedTo(take(0, 0), "in", PX_PER_BAR, AXIS, 120).fades).toEqual({ inFrames: AT_120_BPM_A_BAR_IS_TWO_SECONDS, outFrames: 0 });
    expect(fadeDraggedTo(take(0, 0), "out", -PX_PER_BAR / 2, AXIS, 120).fades).toEqual({ inFrames: 0, outFrames: RATE });
  });

  it("go when a handle is dragged back to its corner or past it", () => {
    expect(fadeDraggedTo(take(RATE, 0), "in", -PX_PER_BAR, AXIS, 120).fades.inFrames).toBe(0);
    expect(fadeDraggedTo(take(0, RATE), "out", PX_PER_BAR, AXIS, 120).fades.outFrames).toBe(0);
  });

  it("stop at each other, within one time through as it sounds", () => {
    expect(fadeDraggedTo(take(0, 3 * RATE), "in", 8 * PX_PER_BAR, AXIS, 120).fades).toEqual({ inFrames: 5 * RATE, outFrames: 3 * RATE });
    expect(fadeDraggedTo(take(6 * RATE, 0, 7 * RATE), "out", -8 * PX_PER_BAR, AXIS, 120).fades).toEqual({ inFrames: 6 * RATE, outFrames: RATE });
  });

  it("are set by a drop that changes them, and by none that leaves them as they were", () => {
    expect(fadeDrop(take(RATE, 0), { fades: { inFrames: RATE, outFrames: 0 } })).toBeNull();
    expect(fadeDrop(take(RATE, 0), { fades: { inFrames: 2 * RATE, outFrames: 0 } })).toEqual({ type: "fadeClip", clipId: 4, inFrames: 2 * RATE, outFrames: 0 });
  });

  it("are shown as they are dragged on the clip dragged alone", () => {
    const fadedClip = { ...clipOverBars(4, "Take", 2, 4, BAR), kind: "audio" as const, fades: take(0, 0).fades };
    const other = { ...fadedClip, id: 5 };

    const shown = clipsWhileFading([fadedClip, other], { clipId: 4, fades: { inFrames: RATE, outFrames: 0 } });

    expect(shown.map((clip) => clip.fades?.inFrames)).toEqual([RATE, 0]);
  });

  it("are typed in seconds, and refused when not a number of seconds or longer together than the clip sounds", () => {
    expect(fadesTyped("1.5", " 0 ", take(0, 0))).toEqual({ type: "fades", fades: { inFrames: 1.5 * RATE, outFrames: 0 } });
    expect(fadesTyped("", "1", take(0, 0))).toEqual({ type: "refused", why: "Type each fade in seconds, 0 or more." });
    expect(fadesTyped("-1", "1", take(0, 0)).type).toBe("refused");
    expect(fadesTyped("soon", "1", take(0, 0)).type).toBe("refused");
    expect(fadesTyped("5", "3.5", take(0, 0))).toEqual({ type: "refused", why: "The two fades come to 8.5 seconds, longer than the clip's 8 seconds." });
  });

  it("are drawn rising and falling along the equal-power curve the engine plays", () => {
    const rising = fadeCurve(0, 100, true);
    const falling = fadeCurve(0, 100, false);

    expect([rising[0].gain, rising.at(-1)?.gain, falling[0].gain, falling.at(-1)?.gain]).toEqual([0, 1, 1, 0]);
    expect(rising[6].gain).toBeCloseTo(Math.SQRT1_2);
  });
});
