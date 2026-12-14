import { useEffect, useRef, useState, type RefObject } from "react";

import { fittedFrame, frameAfter, type FrameChange, type Shown } from "./frameState";
import type { ProposedFrame } from "./proposalFrame";
import type { View, ViewLimits } from "./view";

export interface ViewRequest {
  serial: number;
  show: Shown;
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
  proposed: ProposedFrame | null;
  onViewChange?(view: View): void;
  gridAt(event: { clientX: number; clientY: number }): GridSpot | null;
}

export interface TimelineFrame {
  view: View;
  wheelArea: RefObject<HTMLDivElement | null>;
  dragUnderway: { current: boolean };
}

const sameLimits = (a: ViewLimits, b: ViewLimits) => a.lengthTicks === b.lengthTicks && a.minSpanTicks === b.minSpanTicks;

export function useTimelineFrame({ limits, playheadTick, playing, viewRequest, proposed, onViewChange, gridAt }: TimelineFrameOptions): TimelineFrame {
  const [frame, setFrame] = useState(() => fittedFrame(limits));
  const [limitsSeen, setLimitsSeen] = useState(limits);
  if (!sameLimits(limitsSeen, limits)) {
    setFrame(frameAfter(frame, { kind: "limits" }, limits));
    setLimitsSeen(limits);
  }

  const latest = useRef({ limits, playheadTick, gridAt, onViewChange });
  latest.current = { limits, playheadTick, gridAt, onViewChange };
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
      event.preventDefault();
      if (dragUnderway.current) return;
      const wheel = {
        deltaX: event.deltaX,
        deltaY: event.deltaY,
        inLines: event.deltaMode === WheelEvent.DOM_DELTA_LINE,
        zooming: event.ctrlKey || event.metaKey,
        x: spot.x,
      };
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

  const framedProposal = useRef<number | null>(null);
  useEffect(() => {
    if (!proposed || proposed.id === framedProposal.current) return;
    framedProposal.current = proposed.id;
    changeFrame({ kind: "bring", range: proposed.range });
  }, [proposed?.id, proposed?.range.startTick, proposed?.range.endTick]);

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
