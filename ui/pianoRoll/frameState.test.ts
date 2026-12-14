import { describe, expect, it } from "vitest";

import { fittedFrame, frameAfter, type FrameState } from "./frameState";
import type { ViewLimits, Wheel } from "./view";

const BAR = 3_840;
const limits: ViewLimits = { lengthTicks: 8 * BAR, minSpanTicks: 960 };
const whole = { startTick: 0, endTick: 8 * BAR };

describe("the frame", () => {
  const WIDTH = 768;
  const zoomedIn: FrameState = { view: { startTick: 2 * BAR, endTick: 4 * BAR }, fitted: false };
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

  it("brings a range into view, keeping the zoom when it fits, and moves nothing when it is in view already", () => {
    expect(frameAfter(zoomedIn, { kind: "bring", range: { startTick: 6 * BAR, endTick: 7 * BAR } }, limits)).toEqual({
      view: { startTick: 5 * BAR, endTick: 7 * BAR },
      fitted: false,
    });
    expect(frameAfter(zoomedIn, { kind: "bring", range: { startTick: 3 * BAR, endTick: 4 * BAR } }, limits)).toBe(zoomedIn);
    expect(frameAfter(zoomedIn, { kind: "bring", range: { startTick: 0, endTick: 8 * BAR } }, limits)).toEqual({ view: whole, fitted: true });
  });

  it("shows the start on request, keeping the zoom, and moves nothing when the start is already in view", () => {
    expect(frameAfter(zoomedIn, { kind: "show", show: "start" }, limits)).toEqual({ view: { startTick: 0, endTick: 2 * BAR }, fitted: false });
    const fromTheStart: FrameState = { view: { startTick: 0, endTick: 2 * BAR }, fitted: false };
    expect(frameAfter(fromTheStart, { kind: "show", show: "start" }, limits)).toBe(fromTheStart);
    expect(frameAfter(fittedFrame(limits), { kind: "show", show: "start" }, limits)).toEqual(fittedFrame(limits));
  });

  it("pages to the playhead that ran off it, and is no longer fitted even when the view could not move", () => {
    expect(frameAfter(zoomedIn, { kind: "playheadMoved", fromTick: 3 * BAR, toTick: 5 * BAR }, limits)).toEqual({
      view: { startTick: 5 * BAR, endTick: 7 * BAR },
      fitted: false,
    });
    expect(frameAfter(fittedFrame(limits), { kind: "playheadMoved", fromTick: 7 * BAR, toTick: 8 * BAR }, limits)).toEqual({ view: whole, fitted: false });
  });

  it("stays as it is when the playhead moves within it, or was already off it", () => {
    expect(frameAfter(zoomedIn, { kind: "playheadMoved", fromTick: 2 * BAR, toTick: 3 * BAR }, limits)).toBe(zoomedIn);
    expect(frameAfter(zoomedIn, { kind: "playheadMoved", fromTick: 5 * BAR, toTick: 6 * BAR }, limits)).toBe(zoomedIn);
    const fittedNow = fittedFrame(limits);
    expect(frameAfter(fittedNow, { kind: "playheadMoved", fromTick: BAR, toTick: 2 * BAR }, limits)).toBe(fittedNow);
  });

  it("is a new frame once the playhead ran off it, leaving the frame it came from as it was", () => {
    const before = { view: { ...zoomedIn.view }, fitted: false };
    const paged = frameAfter(before, { kind: "playheadMoved", fromTick: 3 * BAR, toTick: 5 * BAR }, limits);
    expect(paged).not.toBe(before);
    expect(before).toEqual(zoomedIn);
    const fittedNow = fittedFrame(limits);
    const atTheEnd = frameAfter(fittedNow, { kind: "playheadMoved", fromTick: 7 * BAR, toTick: 8 * BAR }, limits);
    expect(atTheEnd).not.toBe(fittedNow);
    expect(atTheEnd.view).not.toBe(fittedNow.view);
    expect(fittedNow).toEqual({ view: whole, fitted: true });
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
