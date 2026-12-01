import { useEffect, useRef, useState } from "react";

import type { ClipView, Tick } from "../bridge";
import { barsTravelled, clipDrop, movedStart, type ClipDropped, type Moving } from "./clipMove";
import type { TimeAxis } from "./geometry";

const DRAG_START_PX = 3;

export interface ClipDragContext {
  axis: TimeAxis | null;
  clips: readonly ClipView[];
  ticksPerBar: Tick;
  lengthTicks: Tick;
}

export interface ClipDragOptions {
  dragUnderway: { current: boolean };
  context(): ClipDragContext;
  onDrop(drop: ClipDropped): void;
}

export interface ClipDrag {
  moving: Moving | null;
  start(clip: ClipView, event: { clientX: number }): void;
}

export function useClipDrag({ dragUnderway, context, onDrop }: ClipDragOptions): ClipDrag {
  const [moving, setMoving] = useState<Moving | null>(null);
  const latest = useRef({ context, onDrop });
  latest.current = { context, onDrop };
  const stopGesture = useRef<() => void>(() => {});
  useEffect(() => () => stopGesture.current(), []);

  function start(clip: ClipView, { clientX: originX }: { clientX: number }) {
    stopGesture.current();
    let dragging = false;

    function startSoFar(pointer: MouseEvent): Tick | null {
      const { axis, ticksPerBar, lengthTicks } = latest.current.context();
      const travel = pointer.clientX - originX;
      dragging ||= Math.abs(travel) >= DRAG_START_PX;
      if (!dragging || !axis) return null;
      return movedStart(clip, barsTravelled(travel, axis, ticksPerBar), ticksPerBar, lengthTicks);
    }
    function onPointerMove(pointer: MouseEvent) {
      const startTick = startSoFar(pointer);
      if (startTick !== null) setMoving({ clipId: clip.id, startTick });
    }
    function onUp(pointer: MouseEvent) {
      if (pointer.button !== 0) return;
      const startTick = startSoFar(pointer);
      stopGesture.current();
      if (startTick === null) return;
      const drop = clipDrop(clip, startTick, latest.current.context().clips);
      if (drop.kind !== "stay") latest.current.onDrop(drop);
    }
    function onKey(event: KeyboardEvent) {
      if (event.key !== "Escape") return;
      event.stopPropagation();
      stopGesture.current();
    }
    window.addEventListener("mousemove", onPointerMove);
    window.addEventListener("mouseup", onUp);
    window.addEventListener("keydown", onKey, true);
    dragUnderway.current = true;
    stopGesture.current = () => {
      window.removeEventListener("mousemove", onPointerMove);
      window.removeEventListener("mouseup", onUp);
      window.removeEventListener("keydown", onKey, true);
      dragUnderway.current = false;
      setMoving(null);
      stopGesture.current = () => {};
    };
  }

  return { moving, start };
}
