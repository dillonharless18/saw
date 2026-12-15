import { useEffect, useState, type PointerEvent } from "react";

import type { TaughtSoundView } from "../../bridge";
import { dropMoves } from "./teachingViews";

export interface SoundDrag {
  held: TaughtSoundView | null;
  over: string | null;
  grab(sound: TaughtSoundView): (event: PointerEvent) => void;
  target(pad: string): {
    onPointerEnter(): void;
    onPointerLeave(): void;
    onPointerUp(): void;
  };
}

export function useSoundDrag(onMove: (id: number, pad: string) => void, busy: boolean): SoundDrag {
  const [held, setHeld] = useState<TaughtSoundView | null>(null);
  const [over, setOver] = useState<string | null>(null);

  useEffect(() => {
    if (held === null) return;
    const letGo = () => {
      setHeld(null);
      setOver(null);
    };
    window.addEventListener("pointerup", letGo);
    window.addEventListener("blur", letGo);
    return () => {
      window.removeEventListener("pointerup", letGo);
      window.removeEventListener("blur", letGo);
    };
  }, [held]);

  return {
    held,
    over,
    grab: (sound) => (event) => {
      if (event.button !== 0 || busy) return;
      setHeld(sound);
    },
    target: (pad) => ({
      onPointerEnter: () => {
        if (held !== null) setOver(pad);
      },
      onPointerLeave: () => setOver((was) => (was === pad ? null : was)),
      onPointerUp: () => {
        if (held !== null && dropMoves(held, pad)) onMove(held.id, pad);
        setHeld(null);
        setOver(null);
      },
    }),
  };
}
