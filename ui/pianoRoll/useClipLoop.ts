import { useRef } from "react";

import type { ClipView, LoopClip } from "../bridge";
import { loopDrop, loopedTo, loopStoppedNotice, type Looping, type LoopRoom } from "./clipLoop";
import type { ClipGestureContext } from "./useClipDrag";
import { useFollowedValue } from "./pointerDrag";

export interface ClipLoopOptions {
  dragUnderway: { current: boolean };
  context(): ClipGestureContext;
  roomFor(clip: ClipView): LoopRoom;
  onLoop(loop: LoopClip, stopped: string | null): void;
}

export interface ClipLoop {
  looping: Looping | null;
  start(clip: ClipView, event: { clientX: number }): void;
}

export function useClipLoop({ dragUnderway, context, roomFor, onLoop }: ClipLoopOptions): ClipLoop {
  const latest = useRef({ context, roomFor, onLoop });
  latest.current = { context, roomFor, onLoop };
  const followed = useFollowedValue<Looping>(dragUnderway);

  return {
    looping: followed.shown,
    start(clip, { clientX: originX }) {
      const room = latest.current.roomFor(clip);
      followed.follow(
        originX,
        (pointer) => {
          const now = latest.current.context();
          if (!now.axis) return null;
          return loopedTo(clip, pointer.clientX - originX, now.axis, now.ticksPerBar, room);
        },
        (looping) => {
          const loop = loopDrop(clip, looping);
          if (loop) latest.current.onLoop(loop, loopStoppedNotice(clip, looping, latest.current.context().ticksPerBar));
        },
      );
    },
  };
}
