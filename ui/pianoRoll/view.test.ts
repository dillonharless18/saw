import { describe, expect, it } from "vitest";

import {
  fitted,
  fittedFrame,
  follow,
  frameAfter,
  keepInside,
  ranOffView,
  scrollBy,
  showing,
  WHEEL_ZOOM_RATE,
  wheelView,
  zoomAt,
  type Frame,
  type ViewLimits,
  type Wheel,
} from "./view";

const BAR = 3_840;
/** An 8-bar project; the view may not be narrower than one beat. */
const limits: ViewLimits = { lengthTicks: 8 * BAR, minSpanTicks: 960 };
const whole = { startTick: 0, endTick: 8 * BAR };

describe("fitting", () => {
  it("shows the whole project", () => {
    expect(fitted(limits)).toEqual(whole);
  });
});

describe("zooming", () => {
  it("halves the span around the tick under the pointer, which stays where it was", () => {
    // Pointer over the middle of the project: bars 3–6 remain.
    expect(zoomAt(whole, 4 * BAR, 0.5, limits)).toEqual({ startTick: 2 * BAR, endTick: 6 * BAR });
    // Pointer a quarter of the way along: it is still a quarter of the way along.
    expect(zoomAt(whole, 2 * BAR, 0.5, limits)).toEqual({ startTick: BAR, endTick: 5 * BAR });
  });

  it("zooms out again around the pointer, stopping at the whole project", () => {
    const middle = { startTick: 2 * BAR, endTick: 6 * BAR };
    expect(zoomAt(middle, 4 * BAR, 2, limits)).toEqual(whole);
    expect(zoomAt(middle, 4 * BAR, 50, limits)).toEqual(whole);
  });

  it("stays inside the project when zooming out near an end", () => {
    const start = { startTick: 0, endTick: 2 * BAR };
    // Anchored at the right edge, doubling would reach back before tick 0.
    expect(zoomAt(start, 2 * BAR, 2, limits)).toEqual({ startTick: 0, endTick: 4 * BAR });
    const end = { startTick: 6 * BAR, endTick: 8 * BAR };
    expect(zoomAt(end, 6 * BAR, 2, limits)).toEqual({ startTick: 4 * BAR, endTick: 8 * BAR });
  });

  it("stops zooming in at one beat", () => {
    const zoomed = zoomAt(whole, 4 * BAR, 0.000_1, limits);
    expect(zoomed.endTick - zoomed.startTick).toBe(960);
    expect(zoomed.startTick).toBeLessThanOrEqual(4 * BAR);
    expect(zoomed.endTick).toBeGreaterThanOrEqual(4 * BAR);
  });

  it("keeps whole ticks", () => {
    const zoomed = zoomAt(whole, 1_234, 0.37, limits);
    expect(Number.isInteger(zoomed.startTick) && Number.isInteger(zoomed.endTick)).toBe(true);
  });
});

describe("scrolling", () => {
  const bars3to4 = { startTick: 2 * BAR, endTick: 4 * BAR };

  it("slides the view along the timeline without changing its span", () => {
    expect(scrollBy(bars3to4, BAR, limits)).toEqual({ startTick: 3 * BAR, endTick: 5 * BAR });
    expect(scrollBy(bars3to4, -BAR / 2, limits)).toEqual({ startTick: 2 * BAR - BAR / 2, endTick: 4 * BAR - BAR / 2 });
  });

  it("stops at the ends of the project", () => {
    expect(scrollBy(bars3to4, -100 * BAR, limits)).toEqual({ startTick: 0, endTick: 2 * BAR });
    expect(scrollBy(bars3to4, 100 * BAR, limits)).toEqual({ startTick: 6 * BAR, endTick: 8 * BAR });
  });
});

describe("a view with nothing in it", () => {
  it("is replaced by the whole project instead of dividing by zero", () => {
    expect(zoomAt({ startTick: 5, endTick: 5 }, 5, 0.5, limits)).toEqual(whole);
  });
});

describe("following the playhead", () => {
  const bars1to2 = { startTick: 0, endTick: 2 * BAR };

  it("leaves the view alone while the playhead is in it", () => {
    expect(follow(bars1to2, BAR, limits)).toBe(bars1to2);
    expect(follow(bars1to2, 0, limits)).toBe(bars1to2);
  });

  it("pages forward so the playhead is at the left edge once it leaves on the right", () => {
    expect(follow(bars1to2, 2 * BAR, limits)).toEqual({ startTick: 2 * BAR, endTick: 4 * BAR });
  });

  it("pages back when the playhead jumps to before the view (a loop wrapping round)", () => {
    const later = { startTick: 4 * BAR, endTick: 6 * BAR };
    expect(follow(later, 0, limits)).toEqual({ startTick: 0, endTick: 2 * BAR });
  });

  it("does not page past the end of the project", () => {
    expect(follow(bars1to2, 7 * BAR, limits)).toEqual({ startTick: 6 * BAR, endTick: 8 * BAR });
  });

  it("has run off the view only when it was in the view and now is not", () => {
    expect(ranOffView(bars1to2, BAR, 2 * BAR)).toBe(true);
    expect(ranOffView(bars1to2, BAR, -1)).toBe(true);
    expect(ranOffView(bars1to2, 0, 2 * BAR - 1)).toBe(false);
  });

  it("has not run off the view when it was already outside it, as after the user scrolled away", () => {
    expect(ranOffView(bars1to2, 3 * BAR, 4 * BAR)).toBe(false);
    expect(ranOffView(bars1to2, 3 * BAR, BAR)).toBe(false);
  });
});

describe("a change of project length", () => {
  it("keeps a fitted view fitted", () => {
    const longer: ViewLimits = { ...limits, lengthTicks: 16 * BAR };
    expect(keepInside(whole, true, longer)).toEqual({ startTick: 0, endTick: 16 * BAR });
    const shorter: ViewLimits = { ...limits, lengthTicks: 2 * BAR };
    expect(keepInside(whole, true, shorter)).toEqual({ startTick: 0, endTick: 2 * BAR });
  });

  it("leaves a zoomed view where it is while it still fits", () => {
    const zoomed = { startTick: BAR, endTick: 2 * BAR };
    const longer: ViewLimits = { ...limits, lengthTicks: 16 * BAR };
    expect(keepInside(zoomed, false, longer)).toEqual(zoomed);
  });

  it("does not mistake a zoomed view that happens to match the project for a fitted one", () => {
    // Zoomed to bars 1–2, the project is then cut to 2 bars and put back to 8: still bars 1–2.
    const zoomed = { startTick: 0, endTick: 2 * BAR };
    const cut: ViewLimits = { ...limits, lengthTicks: 2 * BAR };
    const stillZoomed = keepInside(zoomed, false, cut);
    expect(keepInside(stillZoomed, false, limits)).toEqual(zoomed);
  });

  it("pulls a zoomed view back inside a shorter project", () => {
    const late = { startTick: 6 * BAR, endTick: 8 * BAR };
    const shorter: ViewLimits = { ...limits, lengthTicks: 4 * BAR };
    expect(keepInside(late, false, shorter)).toEqual({ startTick: 2 * BAR, endTick: 4 * BAR });
    const tiny: ViewLimits = { ...limits, lengthTicks: BAR };
    expect(keepInside(late, false, tiny)).toEqual({ startTick: 0, endTick: BAR });
  });
});

describe("a stretch asked for", () => {
  it("is shown as asked when it is inside the project", () => {
    expect(showing({ startTick: BAR, endTick: 2 * BAR }, limits)).toEqual({ startTick: BAR, endTick: 2 * BAR });
  });

  it("is kept inside the project and no narrower than the view may get", () => {
    // Longer than the project: all of it. Narrower than a beat: a beat, from where it was asked to start.
    expect(showing({ startTick: 3 * BAR, endTick: 20 * BAR }, limits)).toEqual(whole);
    expect(showing({ startTick: 100, endTick: 200 }, limits)).toEqual({ startTick: 100, endTick: 100 + limits.minSpanTicks });
  });
});

describe("a wheel event", () => {
  const WIDTH = 768;
  const still: Wheel = { deltaX: 0, deltaY: 0, inLines: false, zooming: false, x: 0 };
  const pinch = (factor: number, x: number): Wheel => ({ ...still, zooming: true, deltaY: Math.log(factor) / WHEEL_ZOOM_RATE, x });
  const bars3to4 = { startTick: 2 * BAR, endTick: 4 * BAR };

  it("zooms around the tick under the pointer when zooming", () => {
    expect(wheelView(whole, pinch(0.5, WIDTH / 2), WIDTH, limits)).toEqual({ startTick: 2 * BAR, endTick: 6 * BAR });
  });

  it("zooms one event no further than 70 px of wheel would", () => {
    const zoomed = wheelView(whole, { ...still, zooming: true, deltaY: -1_000 }, WIDTH, limits);
    expect(zoomed).toEqual({ startTick: 0, endTick: Math.round(8 * BAR * Math.exp(-70 * WHEEL_ZOOM_RATE)) });
  });

  it("keeps the pointer on the grid", () => {
    expect(wheelView(whole, pinch(0.5, -50), WIDTH, limits)).toEqual(wheelView(whole, pinch(0.5, 0), WIDTH, limits));
    expect(wheelView(whole, pinch(0.5, 5_000), WIDTH, limits)).toEqual(wheelView(whole, pinch(0.5, WIDTH), WIDTH, limits));
  });

  it("scrolls by whichever way it moved more, a pixel of wheel for a pixel of grid", () => {
    expect(wheelView(bars3to4, { ...still, deltaX: 96, deltaY: 10 }, WIDTH, limits)).toEqual({ startTick: 2 * BAR + 960, endTick: 4 * BAR + 960 });
    expect(wheelView(bars3to4, { ...still, deltaX: 10, deltaY: -96 }, WIDTH, limits)).toEqual({ startTick: 2 * BAR - 960, endTick: 4 * BAR - 960 });
  });

  it("counts a line of wheel as 16 px", () => {
    expect(wheelView(bars3to4, { ...still, deltaX: 6, inLines: true }, WIDTH, limits)).toEqual(wheelView(bars3to4, { ...still, deltaX: 96 }, WIDTH, limits));
    const lineZoom = { ...still, zooming: true, deltaY: -1, inLines: true };
    expect(wheelView(whole, lineZoom, WIDTH, limits)).toEqual(wheelView(whole, { ...lineZoom, deltaY: -16, inLines: false }, WIDTH, limits));
  });
});

describe("the frame", () => {
  const WIDTH = 768;
  const zoomedIn: Frame = { view: { startTick: 2 * BAR, endTick: 4 * BAR }, fitted: false };
  const outAll: Wheel = { deltaX: 0, deltaY: 1_000, inLines: false, zooming: true, x: 0 };

  it("starts on the whole project, fitted", () => {
    expect(fittedFrame(limits)).toEqual({ view: whole, fitted: true });
  });

  it("is fitted after a wheel event only when it shows the whole project", () => {
    const zoomIn: Wheel = { ...outAll, deltaY: -50 };
    expect(frameAfter(fittedFrame(limits), { kind: "wheel", wheel: zoomIn, width: WIDTH }, limits).fitted).toBe(false);
    let frame = zoomedIn;
    for (let i = 0; i < 5; i++) frame = frameAfter(frame, { kind: "wheel", wheel: outAll, width: WIDTH }, limits);
    expect(frame).toEqual({ view: whole, fitted: true });
  });

  it("shows what a request asks for, fitted when that is all of it", () => {
    expect(frameAfter(zoomedIn, { kind: "show", show: "all" }, limits)).toEqual({ view: whole, fitted: true });
    expect(frameAfter(fittedFrame(limits), { kind: "show", show: { startTick: BAR, endTick: 2 * BAR } }, limits)).toEqual({
      view: { startTick: BAR, endTick: 2 * BAR },
      fitted: false,
    });
    expect(frameAfter(zoomedIn, { kind: "show", show: { startTick: 0, endTick: 20 * BAR } }, limits)).toEqual({ view: whole, fitted: true });
  });

  it("pages to the playhead that ran off it, and is no longer fitted even when the view could not move", () => {
    expect(frameAfter(zoomedIn, { kind: "ranOff", playheadTick: 5 * BAR }, limits)).toEqual({
      view: { startTick: 5 * BAR, endTick: 7 * BAR },
      fitted: false,
    });
    expect(frameAfter(fittedFrame(limits), { kind: "ranOff", playheadTick: 8 * BAR }, limits)).toEqual({ view: whole, fitted: false });
  });

  it("brings the playhead into view when playback starts, leaving fitted as it was", () => {
    expect(frameAfter(zoomedIn, { kind: "playing", playheadTick: 0 }, limits)).toEqual({ view: { startTick: 0, endTick: 2 * BAR }, fitted: false });
    const fittedNow = fittedFrame(limits);
    expect(frameAfter(fittedNow, { kind: "playing", playheadTick: BAR }, limits)).toBe(fittedNow);
  });

  it("keeps a fitted frame fitted when the project's length changes, and any other where it was", () => {
    const longer: ViewLimits = { ...limits, lengthTicks: 16 * BAR };
    expect(frameAfter(fittedFrame(limits), { kind: "limits" }, longer)).toEqual({ view: { startTick: 0, endTick: 16 * BAR }, fitted: true });
    expect(frameAfter(zoomedIn, { kind: "limits" }, longer)).toEqual(zoomedIn);
    const cut: ViewLimits = { ...limits, lengthTicks: 2 * BAR };
    expect(frameAfter(zoomedIn, { kind: "limits" }, cut)).toEqual({ view: { startTick: 0, endTick: 2 * BAR }, fitted: false });
  });
});
