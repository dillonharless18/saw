import { useEffect, useRef, useState, type RefObject } from "react";

import { fittedFrame, frameAfter, ranOffView, type FrameChange, type View, type ViewLimits } from "./view";

export interface ViewRequest {
  serial: number;
  show: "all" | View;
}

export const NO_VIEW_REQUEST: ViewRequest = { serial: 0, show: "all" };

export interface GridSpot {
  x: number;
  width: number;
}

export interface TimelineFrameOptions {
  limits: ViewLimits;
  playheadTick: number;
  playing: boolean;
  viewRequest: ViewRequest;
  onViewChange?(view: View): void;
  gridAt(event: { clientX: number; clientY: number }): GridSpot | null;
}

export interface TimelineFrame {
  view: View;
  wheelArea: RefObject<HTMLDivElement | null>;
  dragUnderway: { current: boolean };
}

const sameLimits = (a: ViewLimits, b: ViewLimits) => a.lengthTicks === b.lengthTicks && a.minSpanTicks === b.minSpanTicks;

export function useTimelineFrame({ limits, playheadTick, playing, viewRequest, onViewChange, gridAt }: TimelineFrameOptions): TimelineFrame {
  const [frame, setFrame] = useState(() => fittedFrame(limits));
  const [limitsSeen, setLimitsSeen] = useState(limits);
  if (!sameLimits(limitsSeen, limits)) {
    setFrame(frameAfter(frame, { kind: "limits" }, limits));
    setLimitsSeen(limits);
  }

  const latest = useRef({ limits, playheadTick, gridAt, onViewChange, view: frame.view });
  latest.current = { limits, playheadTick, gridAt, onViewChange, view: frame.view };
  const dragUnderway = useRef(false);
  const wheelArea = useRef<HTMLDivElement>(null);

  function change(happened: FrameChange) {
    const bounds = latest.current.limits;
    setFrame((now) => frameAfter(now, happened, bounds));
  }

  useEffect(() => {
    const area = wheelArea.current;
    if (!area) return;
    function onWheel(event: WheelEvent) {
      const spot = latest.current.gridAt(event);
      if (!spot) return;
      event.preventDefault();
      if (dragUnderway.current) return;
      const wheel = {
        deltaX: event.deltaX,
        deltaY: event.deltaY,
        inLines: event.deltaMode === WheelEvent.DOM_DELTA_LINE,
        zooming: event.ctrlKey || event.metaKey,
        x: spot.x,
      };
      change({ kind: "wheel", wheel, width: spot.width });
    }
    area.addEventListener("wheel", onWheel, { passive: false });
    return () => area.removeEventListener("wheel", onWheel);
  }, []);

  useEffect(() => {
    latest.current.onViewChange?.(frame.view);
  }, [frame.view.startTick, frame.view.endTick]);

  useEffect(() => {
    if (viewRequest.serial !== 0) change({ kind: "show", show: viewRequest.show });
  }, [viewRequest]);

  const lastPlayheadTick = useRef(playheadTick);
  useEffect(() => {
    const ranOff = ranOffView(latest.current.view, lastPlayheadTick.current, playheadTick);
    lastPlayheadTick.current = playheadTick;
    if (playing && ranOff && !dragUnderway.current) change({ kind: "ranOff", playheadTick });
  }, [playheadTick, playing]);
  useEffect(() => {
    if (playing) change({ kind: "playing", playheadTick: latest.current.playheadTick });
  }, [playing]);

  return { view: frame.view, wheelArea, dragUnderway };
}
