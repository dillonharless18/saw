import { useEffect, useState, type PointerEvent } from "react";

import type { TaughtSoundView } from "../bridge";
import { dropMoves } from "./teachingViews";

export interface PadDrag<Held> {
  held: Held | null;
  over: string | null;
  grab(held: Held): (event: PointerEvent) => void;
  target(pad: string): {
    onPointerEnter(): void;
    onPointerLeave(): void;
    onPointerUp(): void;
  };
}

export type SoundDrag = PadDrag<TaughtSoundView>;

export function useSoundDrag(onMove: (id: number, pad: string) => void, busy: boolean): SoundDrag {
  return usePadDrag<TaughtSoundView>((sound, pad) => onMove(sound.id, pad), busy);
}

export function usePadDrag<Held extends { pad: string }>(onDrop: (held: Held, pad: string) => void, busy: boolean): PadDrag<Held> {
  const [held, setHeld] = useState<Held | null>(null);
  const [over, setOver] = useState<string | null>(null);

  useEffect(() => {
    if (held === null) return;
    const letGo = () => {
      setHeld(null);
      setOver(null);
    };
    const letGoOnEscape = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.stopPropagation();
      letGo();
    };
    window.addEventListener("pointerup", letGo);
    window.addEventListener("blur", letGo);
    window.addEventListener("keydown", letGoOnEscape, true);
    return () => {
      window.removeEventListener("pointerup", letGo);
      window.removeEventListener("blur", letGo);
      window.removeEventListener("keydown", letGoOnEscape, true);
    };
  }, [held]);

  return {
    held,
    over,
    grab: (grabbed) => (event) => {
      if (event.button !== 0 || busy) return;
      setHeld(grabbed);
    },
    target: (pad) => ({
      onPointerEnter: () => {
        if (held !== null) setOver(pad);
      },
      onPointerLeave: () => setOver((was) => (was === pad ? null : was)),
      onPointerUp: () => {
        if (held !== null && dropMoves(held, pad)) onDrop(held, pad);
        setHeld(null);
        setOver(null);
      },
    }),
  };
}
