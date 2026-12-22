import { useRef } from "react";

import type { FadeClip } from "../bridge";
import { fadeDraggedTo, fadeDrop, type FadedClip, type FadeEnd, type Fading } from "./clipFades";
import type { ClipGestureContext } from "./useClipDrag";
import { useFollowedValue } from "./pointerDrag";

export interface ClipFadeOptions {
  dragUnderway: { current: boolean };
  context(): ClipGestureContext;
  tempoBpm: number;
  onFade(fade: FadeClip): void;
}

export interface ClipFade {
  fading: Fading | null;
  start(clip: FadedClip, end: FadeEnd, event: { clientX: number }): void;
}

export function useClipFade({ dragUnderway, context, tempoBpm, onFade }: ClipFadeOptions): ClipFade {
  const latest = useRef({ context, tempoBpm, onFade });
  latest.current = { context, tempoBpm, onFade };
  const followed = useFollowedValue<Fading>(dragUnderway);

  return {
    fading: followed.shown,
    start(clip, end, { clientX: originX }) {
      followed.follow(
        originX,
        (pointer) => {
          const { axis } = latest.current.context();
          return axis && fadeDraggedTo(clip, end, pointer.clientX - originX, axis, latest.current.tempoBpm);
        },
        (fading) => {
          const fade = fadeDrop(clip, fading);
          if (fade) latest.current.onFade(fade);
        },
      );
    },
  };
}
