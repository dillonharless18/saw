import { useEffect, useRef, useState, type RefObject } from "react";

import { fittedFrame, frameAfter, type FrameChange, type Shown } from "./frameState";
import type { TickRange } from "./geometry";
import type { View, ViewLimits, Wheel } from "./view";

export interface ViewRequest {
  serial: number;
  show: Shown;
}

export interface FrameOnce {
  id: number;
  range: TickRange;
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
  frameOnce: FrameOnce | null;
  onViewChange?(view: View): void;
  gridAt(event: { clientX: number; clientY: number }): GridSpot | null;
  wheelIsForRows?(wheel: Wheel, over: EventTarget | null): boolean;
}

export interface TimelineFrame {
  view: View;
  wheelArea: RefObject<HTMLDivElement | null>;
  dragUnderway: { current: boolean };
}

const sameLimits = (a: ViewLimits, b: ViewLimits) => a.lengthTicks === b.lengthTicks && a.minSpanTicks === b.minSpanTicks;

const NO_ROWS_TO_SCROLL = () => false;

export function useTimelineFrame({ limits, playheadTick, playing, viewRequest, frameOnce, onViewChange, gridAt, wheelIsForRows = NO_ROWS_TO_SCROLL }: TimelineFrameOptions): TimelineFrame {
  const [frame, setFrame] = useState(() => fittedFrame(limits));
  const [limitsSeen, setLimitsSeen] = useState(limits);
  if (!sameLimits(limitsSeen, limits)) {
    setFrame(frameAfter(frame, { kind: "limits" }, limits));
    setLimitsSeen(limits);
  }

  const latest = useRef({ limits, playheadTick, gridAt, onViewChange, wheelIsForRows });
  latest.current = { limits, playheadTick, gridAt, onViewChange, wheelIsForRows };
  const dragUnderway = useRef(false);
  const wheelArea = useRef<HTMLDivElement>(null);

  function changeFrame(happened: FrameChange) {
    const bounds = latest.current.limits;
    setFrame((now) => frameAfter(now, happened, bounds));
  }

  useEffect(() => {
    const area = wheelArea.current;
    if (!area) return;
    function onWheel(event: WheelEvent) {
      const spot = latest.current.gridAt(event);
      if (!spot) return;
      const wheel = {
        deltaX: event.deltaX,
        deltaY: event.deltaY,
        inLines: event.deltaMode === WheelEvent.DOM_DELTA_LINE,
        zooming: event.ctrlKey || event.metaKey,
        x: spot.x,
      };
      if (!dragUnderway.current && latest.current.wheelIsForRows(wheel, event.target)) return;
      event.preventDefault();
      if (dragUnderway.current) return;
      changeFrame({ kind: "wheel", wheel, width: spot.width });
    }
    area.addEventListener("wheel", onWheel, { passive: false });
    return () => area.removeEventListener("wheel", onWheel);
  }, []);

  useEffect(() => {
    latest.current.onViewChange?.(frame.view);
  }, [frame.view.startTick, frame.view.endTick]);

  useEffect(() => {
    if (viewRequest.serial !== 0) changeFrame({ kind: "show", show: viewRequest.show });
  }, [viewRequest]);

  const framedId = useRef<number | null>(null);
  useEffect(() => {
    if (!frameOnce || frameOnce.id === framedId.current) return;
    framedId.current = frameOnce.id;
    changeFrame({ kind: "bring", range: frameOnce.range });
  }, [frameOnce?.id]);

  const lastPlayheadTick = useRef(playheadTick);
  useEffect(() => {
    const fromTick = lastPlayheadTick.current;
    lastPlayheadTick.current = playheadTick;
    if (playing && !dragUnderway.current) changeFrame({ kind: "playheadMoved", fromTick, toTick: playheadTick });
  }, [playheadTick, playing]);
  useEffect(() => {
    if (playing) changeFrame({ kind: "playing", playheadTick: latest.current.playheadTick });
  }, [playing]);

  return { view: frame.view, wheelArea, dragUnderway };
}
