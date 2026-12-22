import { useRef } from "react";

import type { CrossfadeClips } from "../bridge";
import { crossfadeDraggedTo, crossfadeDrop, type Crossfading, type JoinedClip } from "./clipCrossfades";
import type { ClipGestureContext } from "./useClipDrag";
import { useFollowedValue } from "./pointerDrag";

export interface ClipCrossfadeOptions {
  dragUnderway: { current: boolean };
  context(): ClipGestureContext;
  tempoBpm: number;
  onCrossfade(crossfade: CrossfadeClips): void;
}

export interface ClipCrossfadeGesture {
  crossfading: Crossfading | null;
  start(clip: JoinedClip, event: { clientX: number }): void;
}

export function useClipCrossfade({ dragUnderway, context, tempoBpm, onCrossfade }: ClipCrossfadeOptions): ClipCrossfadeGesture {
  const latest = useRef({ context, tempoBpm, onCrossfade });
  latest.current = { context, tempoBpm, onCrossfade };
  const followed = useFollowedValue<Crossfading>(dragUnderway);

  return {
    crossfading: followed.shown,
    start(clip, { clientX: originX }) {
      followed.follow(
        originX,
        (pointer) => {
          const { axis } = latest.current.context();
          return axis && crossfadeDraggedTo(clip, pointer.clientX - originX, axis, latest.current.tempoBpm);
        },
        (crossfading) => {
          const crossfade = crossfadeDrop(clip, crossfading);
          if (crossfade) latest.current.onCrossfade(crossfade);
        },
      );
    },
  };
}
