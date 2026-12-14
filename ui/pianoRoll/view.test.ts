import { describe, expect, it } from "vitest";

import {
  bringIntoView,
  fitted,
  follow,
  isFitted,
  viewBringing,
  viewFromBarLineBefore,
  keepInside,
  ranOffView,
  scrollBy,
  showing,
  WHEEL_ZOOM_RATE,
  wheelView,
  zoomAt,
  type ViewLimits,
  type Wheel,
} from "./view";

const BAR = 3_840;
const BEAT = 960;
const limits: ViewLimits = { lengthTicks: 8 * BAR, minSpanTicks: BEAT };
const whole = { startTick: 0, endTick: 8 * BAR };

describe("fitting", () => {
  it("shows the whole project", () => {
    expect(fitted(limits)).toEqual(whole);
  });

  it("counts a view as fitted only when it shows the whole project", () => {
    expect(isFitted(whole, limits)).toBe(true);
    expect(isFitted({ startTick: 0, endTick: 2 * BAR }, limits)).toBe(false);
    expect(isFitted(whole, { ...limits, lengthTicks: 16 * BAR })).toBe(false);
  });
});

describe("zooming", () => {
  it("halves the span around the tick under the pointer, which stays where it was", () => {
    const pointerInTheMiddle = 4 * BAR;
    const bars3to6 = { startTick: 2 * BAR, endTick: 6 * BAR };
    expect(zoomAt(whole, pointerInTheMiddle, 0.5, limits)).toEqual(bars3to6);
    const pointerAQuarterAlong = 2 * BAR;
    const stillAQuarterAlong = { startTick: BAR, endTick: 5 * BAR };
    expect(zoomAt(whole, pointerAQuarterAlong, 0.5, limits)).toEqual(stillAQuarterAlong);
  });

  it("zooms out again around the pointer, stopping at the whole project", () => {
    const middle = { startTick: 2 * BAR, endTick: 6 * BAR };
    expect(zoomAt(middle, 4 * BAR, 2, limits)).toEqual(whole);
    expect(zoomAt(middle, 4 * BAR, 50, limits)).toEqual(whole);
  });

  it("stays inside the project when zooming out near an end, where doubling around the pointer would reach past it", () => {
    const start = { startTick: 0, endTick: 2 * BAR };
    const pointerAtTheRightEdge = 2 * BAR;
    expect(zoomAt(start, pointerAtTheRightEdge, 2, limits)).toEqual({ startTick: 0, endTick: 4 * BAR });
    const end = { startTick: 6 * BAR, endTick: 8 * BAR };
    expect(zoomAt(end, 6 * BAR, 2, limits)).toEqual({ startTick: 4 * BAR, endTick: 8 * BAR });
  });

  it("stops zooming in at one beat", () => {
    const zoomed = zoomAt(whole, 4 * BAR, 0.000_1, limits);
    expect(zoomed.endTick - zoomed.startTick).toBe(BEAT);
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

  it("leaves the very same view alone while the playhead is in it, since nothing needs to move", () => {
    expect(follow(bars1to2, BAR, limits)).toBe(bars1to2);
    expect(follow(bars1to2, 0, limits)).toBe(bars1to2);
  });

  it("pages forward so the playhead is at the left edge once it leaves on the right", () => {
    expect(follow(bars1to2, 2 * BAR, limits)).toEqual({ startTick: 2 * BAR, endTick: 4 * BAR });
  });

  it("pages back when the playhead jumps to before the view (a cycle wrapping round)", () => {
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
    const bars1to2 = { startTick: 0, endTick: 2 * BAR };
    const cutTo2Bars: ViewLimits = { ...limits, lengthTicks: 2 * BAR };
    const stillZoomed = keepInside(bars1to2, false, cutTo2Bars);
    expect(keepInside(stillZoomed, false, limits)).toEqual(bars1to2);
  });

  it("pulls a zoomed view back inside a shorter project, narrowing it if it must", () => {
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

  it("is kept inside the project: all of it, when longer than the project", () => {
    expect(showing({ startTick: 3 * BAR, endTick: 20 * BAR }, limits)).toEqual(whole);
  });

  it("is no narrower than the view may get: a beat from where it was asked to start, when narrower than one", () => {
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

describe("bringing a range into view", () => {
  const bars3and4 = { startTick: 2 * BAR, endTick: 4 * BAR };

  it("moves nothing when the range is already in view", () => {
    expect(bringIntoView(bars3and4, { startTick: 2 * BAR + BEAT, endTick: 4 * BAR }, limits)).toBe(bars3and4);
  });

  it("scrolls back to a range that lies before the view, keeping the zoom", () => {
    expect(bringIntoView(bars3and4, { startTick: 0, endTick: BAR }, limits)).toEqual({ startTick: 0, endTick: 2 * BAR });
  });

  it("scrolls on to a range that lies after the view, keeping the zoom and ending where the range ends", () => {
    expect(bringIntoView(bars3and4, { startTick: 5 * BAR, endTick: 6 * BAR + BEAT }, limits)).toEqual({ startTick: 4 * BAR + BEAT, endTick: 6 * BAR + BEAT });
  });

  it("scrolls the least to take in a range that is partly in view", () => {
    expect(bringIntoView(bars3and4, { startTick: 3 * BAR, endTick: 5 * BAR }, limits)).toEqual({ startTick: 3 * BAR, endTick: 5 * BAR });
  });

  it("zooms out to the range only when it is wider than the view", () => {
    expect(bringIntoView(bars3and4, { startTick: BAR, endTick: 6 * BAR }, limits)).toEqual({ startTick: BAR, endTick: 6 * BAR });
  });
});

describe("the view that starts on a clip's bar", () => {
  const BAR = 1920;

  it("starts on the bar line at or before the tick and keeps the span in view", () => {
    expect(viewFromBarLineBefore(5 * BAR + 480, { startTick: 0, endTick: 2 * BAR }, BAR)).toEqual({ startTick: 5 * BAR, endTick: 7 * BAR });
  });

  it("asks for nothing while the editor has not said what it shows", () => {
    expect(viewFromBarLineBefore(5 * BAR, null, BAR)).toBeNull();
  });
});

describe("the view that brings a note into sight", () => {
  const BAR = 1920;
  const twoBars = { startTick: 0, endTick: 2 * BAR };

  it("is none while the note is in view", () => {
    expect(viewBringing(BAR + 480, twoBars, BAR)).toBeNull();
  });

  it("starts on the note's bar line, keeping the span, when the note is out of view", () => {
    expect(viewBringing(5 * BAR + 480, twoBars, BAR)).toEqual({ startTick: 5 * BAR, endTick: 7 * BAR });
    expect(viewBringing(2 * BAR, twoBars, BAR)).toEqual({ startTick: 2 * BAR, endTick: 4 * BAR });
  });
});
