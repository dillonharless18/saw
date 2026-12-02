import { useRef } from "react";

import type { ClipView, ResizeClip } from "../bridge";
import { resizeDrop, resizedEnd, type Resizing } from "./clipResize";
import type { ClipGestureContext } from "./useClipDrag";
import { useFollowedValue } from "./pointerDrag";

export interface ClipResizeOptions {
  dragUnderway: { current: boolean };
  context(): ClipGestureContext;
  onResize(resize: ResizeClip): void;
}

export interface ClipResize {
  resizing: Resizing | null;
  start(clip: ClipView, event: { clientX: number }): void;
}

export function useClipResize({ dragUnderway, context, onResize }: ClipResizeOptions): ClipResize {
  const latest = useRef({ context, onResize });
  latest.current = { context, onResize };
  const followed = useFollowedValue<Resizing>(dragUnderway);

  function start(clip: ClipView, { clientX: originX }: { clientX: number }) {
    followed.follow(
      originX,
      (pointer) => {
        const { axis, ticksPerBar, lengthTicks } = latest.current.context();
        if (!axis) return null;
        return { clipId: clip.id, endTick: resizedEnd(clip, pointer.clientX - originX, axis, ticksPerBar, lengthTicks) };
      },
      (resizing) => {
        const resize = resizeDrop(clip, resizing.endTick);
        if (resize !== null) latest.current.onResize(resize);
      },
    );
  }

  return { resizing: followed.shown, start };
}
