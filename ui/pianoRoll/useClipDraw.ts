import { useRef, useState } from "react";

import type { Tick } from "../bridge";
import { unitsSpanned, type TickRange } from "./geometry";
import { usePointerDrag } from "./pointerDrag";

export interface ClipDrawContext {
  ticksPerBar: Tick;
  lengthTicks: Tick;
}

export interface ClipDrawOptions {
  dragUnderway: { current: boolean };
  context(): ClipDrawContext;
  onDraw(drawn: TickRange): void;
}

export interface ClipDraw {
  drawing: TickRange | null;
  start(originX: number, tickAt: (clientX: number) => Tick | null): void;
}

export function useClipDraw({ dragUnderway, context, onDraw }: ClipDrawOptions): ClipDraw {
  const [drawing, setDrawing] = useState<TickRange | null>(null);
  const latest = useRef({ context, onDraw });
  latest.current = { context, onDraw };
  const follow = usePointerDrag(dragUnderway);

  function start(originX: number, tickAt: (clientX: number) => Tick | null) {
    const fromTick = tickAt(originX);
    if (fromTick !== null) drawFrom(fromTick, originX, tickAt);
  }

  function drawFrom(fromTick: Tick, originX: number, tickAt: (clientX: number) => Tick | null) {
    function drawnTo(pointer: MouseEvent): TickRange | null {
      const toTick = tickAt(pointer.clientX);
      if (toTick === null) return null;
      const { ticksPerBar, lengthTicks } = latest.current.context();
      return unitsSpanned(fromTick, toTick, ticksPerBar, lengthTicks);
    }
    follow(originX, {
      onDrag(pointer) {
        const drawn = drawnTo(pointer);
        if (drawn) setDrawing(drawn);
      },
      onDrop(pointer) {
        const drawn = drawnTo(pointer);
        if (drawn) latest.current.onDraw(drawn);
      },
      onEnd: () => setDrawing(null),
    });
  }

  return { drawing, start };
}
