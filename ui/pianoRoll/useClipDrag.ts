import { useRef, useState } from "react";

import type { ClipView, MoveClip, Tick } from "../bridge";
import { barsTravelled, clipDrop, movedStart, type Moving } from "./clipMove";
import type { TimeAxis } from "./geometry";
import { usePointerDrag } from "./pointerDrag";

export interface ClipDragContext {
  axis: TimeAxis | null;
  ticksPerBar: Tick;
  lengthTicks: Tick;
}

export interface ClipDragOptions {
  dragUnderway: { current: boolean };
  context(): ClipDragContext;
  onDrop(move: MoveClip): void;
}

export interface ClipDrag {
  moving: Moving | null;
  start(clip: ClipView, event: { clientX: number }): void;
}

export function useClipDrag({ dragUnderway, context, onDrop }: ClipDragOptions): ClipDrag {
  const [moving, setMoving] = useState<Moving | null>(null);
  const latest = useRef({ context, onDrop });
  latest.current = { context, onDrop };
  const follow = usePointerDrag(dragUnderway);

  function start(clip: ClipView, { clientX: originX }: { clientX: number }) {
    function startAt(pointer: MouseEvent): Tick | null {
      const { axis, ticksPerBar, lengthTicks } = latest.current.context();
      if (!axis) return null;
      return movedStart(clip, barsTravelled(pointer.clientX - originX, axis, ticksPerBar), ticksPerBar, lengthTicks);
    }
    follow(originX, {
      onDrag(pointer) {
        const startTick = startAt(pointer);
        if (startTick !== null) setMoving({ clipId: clip.id, startTick });
      },
      onDrop(pointer) {
        const startTick = startAt(pointer);
        const move = startTick === null ? null : clipDrop(clip, startTick);
        if (move !== null) latest.current.onDrop(move);
      },
      onEnd: () => setMoving(null),
    });
  }

  return { moving, start };
}
