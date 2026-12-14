import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { NO_VIEW_REQUEST, useTimelineFrame, type TimelineFrame, type TimelineFrameOptions, type ViewRequest } from "./timelineFrame";
import { WHEEL_ZOOM_RATE, type View } from "./view";

afterEach(cleanup);

const BAR = 3_840;
const WIDTH = 800;
const LIMITS = { lengthTicks: 8 * BAR, minSpanTicks: 960 };

type StripProps = Omit<TimelineFrameOptions, "gridAt">;

const defaults: StripProps = { limits: LIMITS, playheadTick: 0, playing: false, viewRequest: NO_VIEW_REQUEST, frameOnce: null };

function renderStrip(props: Partial<StripProps> = {}) {
  const shown: { frame: TimelineFrame | null } = { frame: null };
  function Strip(stripProps: StripProps) {
    const frame = useTimelineFrame({ ...stripProps, gridAt: (event) => ({ x: event.clientX, width: WIDTH }) });
    shown.frame = frame;
    return <div ref={frame.wheelArea} aria-label="Strip" />;
  }
  const strip = (next: Partial<StripProps>) => <Strip {...defaults} {...props} {...next} />;
  const { rerender } = render(strip({}));
  return {
    area: screen.getByLabelText("Strip"),
    view: () => shown.frame!.view,
    dragUnderway: () => shown.frame!.dragUnderway,
    rerender: (next: Partial<StripProps>) => act(() => rerender(strip(next))),
  };
}

function pinch(area: HTMLElement, factor: number, clientX: number) {
  return act(() => {
    fireEvent.wheel(area, { deltaY: Math.log(factor) / WHEEL_ZOOM_RATE, ctrlKey: true, clientX });
  });
}

const request = (serial: number, show: ViewRequest["show"]): ViewRequest => ({ serial, show });

describe("a timeline frame used by something that is not the piano roll", () => {
  it("shows the whole project at first", () => {
    const { view } = renderStrip();
    expect(view()).toEqual({ startTick: 0, endTick: 8 * BAR });
  });

  it("zooms on a pinch over its wheel area, around the pointer", async () => {
    const { area, view } = renderStrip();
    await pinch(area, 0.5, WIDTH / 2);
    expect(view()).toEqual({ startTick: 2 * BAR, endTick: 6 * BAR });
  });

  it("scrolls on a swipe and keeps the page from scrolling", async () => {
    const { area, view } = renderStrip();
    await pinch(area, 0.5, WIDTH / 2);
    let leftToThePage = true;
    await act(() => {
      leftToThePage = fireEvent.wheel(area, { deltaX: 100 });
    });
    expect(leftToThePage).toBe(false);
    expect(view()).toEqual({ startTick: 2 * BAR + 1_920, endTick: 6 * BAR + 1_920 });
  });

  it("swallows the wheel while a drag is under way", async () => {
    const { area, view, dragUnderway } = renderStrip();
    dragUnderway().current = true;
    let leftToThePage = true;
    await act(() => {
      leftToThePage = fireEvent.wheel(area, { deltaY: -50, ctrlKey: true, clientX: 0 });
    });
    expect(leftToThePage).toBe(false);
    expect(view()).toEqual({ startTick: 0, endTick: 8 * BAR });
  });

  it("follows the playhead while playing, but not while a drag is under way", async () => {
    const { rerender, view, dragUnderway } = renderStrip({ viewRequest: request(1, { startTick: 0, endTick: 2 * BAR }) });
    await rerender({ playing: true, playheadTick: BAR });
    dragUnderway().current = true;
    await rerender({ playing: true, playheadTick: 2 * BAR });
    expect(view()).toEqual({ startTick: 0, endTick: 2 * BAR });

    dragUnderway().current = false;
    await rerender({ playing: true, playheadTick: BAR });
    await rerender({ playing: true, playheadTick: 3 * BAR });
    expect(view()).toEqual({ startTick: 3 * BAR, endTick: 5 * BAR });
  });

  it("shows what a request asks for, and the whole project again on Fit", async () => {
    const { rerender, view } = renderStrip();
    await rerender({ viewRequest: request(1, { startTick: BAR, endTick: 2 * BAR }) });
    expect(view()).toEqual({ startTick: BAR, endTick: 2 * BAR });
    await rerender({ viewRequest: request(2, "all") });
    expect(view()).toEqual({ startTick: 0, endTick: 8 * BAR });
  });

  it("brings a proposal's bars into view once, when it opens", async () => {
    const bars1and2 = request(1, { startTick: 0, endTick: 2 * BAR });
    const { rerender, view } = renderStrip({ viewRequest: bars1and2 });
    const bars5and6 = { startTick: 4 * BAR, endTick: 6 * BAR };
    await rerender({ frameOnce: { id: 7, range: bars5and6 } });
    expect(view()).toEqual(bars5and6);

    await rerender({ frameOnce: { id: 7, range: bars5and6 }, viewRequest: request(2, { startTick: 0, endTick: 2 * BAR }) });
    await rerender({ frameOnce: { id: 7, range: { startTick: 6 * BAR, endTick: 7 * BAR } } });
    expect(view()).toEqual({ startTick: 0, endTick: 2 * BAR });

    await rerender({ frameOnce: { id: 8, range: { startTick: 6 * BAR, endTick: 7 * BAR } } });
    expect(view()).toEqual({ startTick: 5 * BAR, endTick: 7 * BAR });
  });

  it("zooms out to a proposal's bars only when they cannot fit at the zoom it has", async () => {
    const { rerender, view } = renderStrip({ viewRequest: request(1, { startTick: 0, endTick: 2 * BAR }) });
    await rerender({ frameOnce: { id: 1, range: { startTick: 3 * BAR, endTick: 7 * BAR } } });
    expect(view()).toEqual({ startTick: 3 * BAR, endTick: 7 * BAR });
  });

  it("moves nothing for a proposal already in view", async () => {
    const heard: View[] = [];
    const { rerender } = renderStrip({ onViewChange: (view) => heard.push(view) });
    await rerender({ frameOnce: { id: 1, range: { startTick: BAR, endTick: 2 * BAR } } });
    expect(heard).toEqual([{ startTick: 0, endTick: 8 * BAR }]);
  });

  it("stays fitted when the project gets longer", async () => {
    const { rerender, view } = renderStrip();
    await rerender({ limits: { ...LIMITS, lengthTicks: 16 * BAR } });
    expect(view()).toEqual({ startTick: 0, endTick: 16 * BAR });
  });

  it("tells its listener each view it moves to", async () => {
    const heard: View[] = [];
    const { area } = renderStrip({ onViewChange: (view) => heard.push(view) });
    await pinch(area, 0.5, WIDTH / 2);
    expect(heard).toEqual([
      { startTick: 0, endTick: 8 * BAR },
      { startTick: 2 * BAR, endTick: 6 * BAR },
    ]);
  });

  it("leaves the wheel to the page before it has been measured", async () => {
    function Unmeasured() {
      const frame = useTimelineFrame({ ...defaults, gridAt: () => null });
      return <div ref={frame.wheelArea} aria-label="Unmeasured" />;
    }
    render(<Unmeasured />);
    let leftToThePage = false;
    await act(() => {
      leftToThePage = fireEvent.wheel(screen.getByLabelText("Unmeasured"), { deltaY: 10 });
    });
    expect(leftToThePage).toBe(true);
  });
});
