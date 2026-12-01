import { useRef } from "react";

import type { Tick } from "../bridge";
import { unitsSpanned, type TickRange } from "./geometry";
import { useFollowedValue } from "./pointerDrag";

export interface ClipDrawContext {
  ticksPerBar: Tick;
  lengthTicks: Tick;
}

export interface ClipDrawOptions {
  dragUnderway: { current: boolean };
  context(): ClipDrawContext;
  onDraw(drawn: TickRange): void;
}

export interface DrawPress {
  originX: number;
  tickAt(clientX: number): Tick | null;
}

export interface ClipDraw {
  drawing: TickRange | null;
  start(press: DrawPress): void;
}

export function useClipDraw({ dragUnderway, context, onDraw }: ClipDrawOptions): ClipDraw {
  const latest = useRef({ context, onDraw });
  latest.current = { context, onDraw };
  const followed = useFollowedValue<TickRange>(dragUnderway);

  function start({ originX, tickAt }: DrawPress) {
    const fromTick = tickAt(originX);
    if (fromTick === null) return;
    followed.follow(
      originX,
      (pointer) => {
        const toTick = tickAt(pointer.clientX);
        if (toTick === null) return null;
        const { ticksPerBar, lengthTicks } = latest.current.context();
        return unitsSpanned(fromTick, toTick, ticksPerBar, lengthTicks);
      },
      (drawn) => latest.current.onDraw(drawn),
    );
  }

  return { drawing: followed.shown, start };
}
