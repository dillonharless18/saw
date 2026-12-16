import { useState } from "react";

import type { TrackView } from "./bridge";
import { MASTER_STRIP, trackStrip } from "./effectsMenu";
import type { MoveEffect } from "./TrackEffects";

export type CarriedFrom = { strip: "track"; track: TrackView } | { strip: "master" };

export interface Carried {
  from: CarriedFrom;
  place: number;
}

export interface Carrying {
  carried: Carried | null;
  onCarry(carried: Carried | null): void;
  onDropOnTrack(onto: TrackView): void;
  onDropOnMaster(): void;
}

const takesTheDrop = (carrying: Carrying, from: CarriedFrom["strip"], setOver: (over: boolean) => void) => (event: React.DragEvent) => {
  if (carrying.carried?.from.strip !== from) return;
  event.preventDefault();
  if (event.dataTransfer) event.dataTransfer.dropEffect = "move";
  setOver(true);
};

export function useDropTarget(carrying: Carrying, from: CarriedFrom["strip"], onDrop: () => void) {
  const [over, setOver] = useState(false);
  return {
    over,
    onDragOver: takesTheDrop(carrying, from, setOver),
    onDragLeave: () => setOver(false),
    onDrop: (event: React.DragEvent) => {
      event.preventDefault();
      setOver(false);
      onDrop();
    },
  };
}

export function useCarrying(onMoveEffect: MoveEffect, effectsOnTheMaster: number): Carrying {
  const [carried, setCarried] = useState<Carried | null>(null);
  return {
    carried,
    onCarry: setCarried,
    onDropOnTrack(onto) {
      if (carried?.from.strip === "track") onMoveEffect(trackStrip(carried.from.track), carried.place, trackStrip(onto), onto.effects.length);
      setCarried(null);
    },
    onDropOnMaster() {
      if (carried?.from.strip === "master") onMoveEffect(MASTER_STRIP, carried.place, MASTER_STRIP, effectsOnTheMaster);
      setCarried(null);
    },
  };
}
