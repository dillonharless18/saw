import { useState } from "react";

import type { BusView, EffectStrip, TrackView } from "./bridge";
import { busStrip } from "./busActions";
import { MASTER_STRIP, trackStrip } from "./effectsMenu";
import type { MoveEffect } from "./TrackEffects";

export type MixStrip = { strip: "track"; track: TrackView } | { strip: "bus"; bus: BusView } | { strip: "master" };

export interface Carried {
  from: MixStrip;
  place: number;
}

export interface Carrying {
  carried: Carried | null;
  onCarry(carried: Carried | null): void;
  onDrop(onto: MixStrip): void;
}

export interface EffectMove {
  from: EffectStrip;
  place: number;
  onto: EffectStrip;
  effectsOnto: number;
}

export function effectStripOf(strip: MixStrip): EffectStrip {
  if (strip.strip === "track") return trackStrip(strip.track);
  if (strip.strip === "bus") return busStrip(strip.bus);
  return MASTER_STRIP;
}

function effectsOn(strip: MixStrip, effectsOnTheMaster: number): number {
  if (strip.strip === "track") return strip.track.effects.length;
  if (strip.strip === "bus") return strip.bus.effects.length;
  return effectsOnTheMaster;
}

export const takesTheEffect = (onto: MixStrip, carried: Carried | null): carried is Carried => carried?.from.strip === onto.strip;

export function moveOnto(onto: MixStrip, carried: Carried | null, effectsOnTheMaster: number): EffectMove | null {
  if (!takesTheEffect(onto, carried)) return null;
  return { from: effectStripOf(carried.from), place: carried.place, onto: effectStripOf(onto), effectsOnto: effectsOn(onto, effectsOnTheMaster) };
}

const takesTheDrop = (carrying: Carrying, onto: MixStrip, setOver: (over: boolean) => void) => (event: React.DragEvent) => {
  if (!takesTheEffect(onto, carrying.carried)) return;
  event.preventDefault();
  if (event.dataTransfer) event.dataTransfer.dropEffect = "move";
  setOver(true);
};

export function useDropTarget(carrying: Carrying, onto: MixStrip) {
  const [over, setOver] = useState(false);
  return {
    over,
    onDragOver: takesTheDrop(carrying, onto, setOver),
    onDragLeave: () => setOver(false),
    onDrop: (event: React.DragEvent) => {
      event.preventDefault();
      setOver(false);
      carrying.onDrop(onto);
    },
  };
}

export function useCarrying(onMoveEffect: MoveEffect, effectsOnTheMaster: number): Carrying {
  const [carried, setCarried] = useState<Carried | null>(null);
  return {
    carried,
    onCarry: setCarried,
    onDrop(onto) {
      const move = moveOnto(onto, carried, effectsOnTheMaster);
      if (move) onMoveEffect(move.from, move.place, move.onto, move.effectsOnto);
      setCarried(null);
    },
  };
}
