import { useRef } from "react";

import type { ClipView, ResizeClip } from "../bridge";
import { resizeDrop, resizedEnd, resizedStart, type Edges, type Resizing } from "./clipResize";
import type { TimeAxis } from "./geometry";
import type { ClipGestureContext } from "./useClipDrag";
import { useFollowedValue } from "./pointerDrag";

export interface ClipResizeOptions {
  dragUnderway: { current: boolean };
  context(): ClipGestureContext;
  onResize(resize: ResizeClip): void;
}

export interface EdgeGesture {
  start(clip: ClipView, event: { clientX: number }): void;
}

export interface ClipResize {
  resizing: Resizing | null;
  byTheStart: EdgeGesture;
  byTheEnd: EdgeGesture;
}

type EdgesAfter = (clip: ClipView, travelPx: number, axis: TimeAxis, context: ClipGestureContext) => Edges;

const startDragged: EdgesAfter = (clip, travelPx, axis, { ticksPerBar }) => ({
  startTick: resizedStart(clip, travelPx, axis, ticksPerBar),
  endTick: clip.endTick,
});

const endDragged: EdgesAfter = (clip, travelPx, axis, { ticksPerBar, lengthTicks }) => ({
  startTick: clip.startTick,
  endTick: resizedEnd(clip, travelPx, axis, ticksPerBar, lengthTicks),
});

export function useClipResize({ dragUnderway, context, onResize }: ClipResizeOptions): ClipResize {
  const latest = useRef({ context, onResize });
  latest.current = { context, onResize };
  const followed = useFollowedValue<Resizing>(dragUnderway);

  const dragging = (edgesAfter: EdgesAfter): EdgeGesture => ({
    start(clip, { clientX: originX }) {
      followed.follow(
        originX,
        (pointer) => {
          const now = latest.current.context();
          if (!now.axis) return null;
          return { clipId: clip.id, ...edgesAfter(clip, pointer.clientX - originX, now.axis, now) };
        },
        (resizing) => {
          const resize = resizeDrop(clip, resizing);
          if (resize !== null) latest.current.onResize(resize);
        },
      );
    },
  });

  return { resizing: followed.shown, byTheStart: dragging(startDragged), byTheEnd: dragging(endDragged) };
}
