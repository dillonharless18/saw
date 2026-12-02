import { useRef } from "react";

import type { ClipView, MoveClip, Tick } from "../bridge";
import { barsTravelled, clipDrop, movedStart, type Moving } from "./clipMove";
import type { TimeAxis } from "./geometry";
import { useFollowedValue } from "./pointerDrag";

export interface ClipGestureContext {
  axis: TimeAxis | null;
  ticksPerBar: Tick;
  lengthTicks: Tick;
}

export interface ClipDragOptions {
  dragUnderway: { current: boolean };
  context(): ClipGestureContext;
  onDrop(move: MoveClip): void;
}

export interface ClipDrag {
  moving: Moving | null;
  start(clip: ClipView, event: { clientX: number }): void;
}

export function useClipDrag({ dragUnderway, context, onDrop }: ClipDragOptions): ClipDrag {
  const latest = useRef({ context, onDrop });
  latest.current = { context, onDrop };
  const followed = useFollowedValue<Moving>(dragUnderway);

  function start(clip: ClipView, { clientX: originX }: { clientX: number }) {
    function startAt(pointer: MouseEvent): Tick | null {
      const { axis, ticksPerBar, lengthTicks } = latest.current.context();
      if (!axis) return null;
      return movedStart(clip, barsTravelled(pointer.clientX - originX, axis, ticksPerBar), ticksPerBar, lengthTicks);
    }
    followed.follow(
      originX,
      (pointer) => {
        const startTick = startAt(pointer);
        return startTick === null ? null : { clipId: clip.id, startTick };
      },
      (moving) => {
        const move = clipDrop(clip, moving.startTick);
        if (move !== null) latest.current.onDrop(move);
      },
    );
  }

  return { moving: followed.shown, start };
}
