import type { Tick } from "./bridge";
import { overlap, type TickRange } from "./pianoRoll/geometry";
import type { View } from "./pianoRoll/view";

const WHOLE = 100;

export interface SongSpan {
  left: number;
  width: number;
}

export const songShare = (tick: Tick, lengthTicks: Tick) => (Math.min(tick, lengthTicks) / lengthTicks) * WHOLE;

export function songSpan(range: TickRange, lengthTicks: Tick): SongSpan | null {
  const shown = overlap(range, { startTick: 0, endTick: lengthTicks });
  if (!shown) return null;
  const left = songShare(shown.startTick, lengthTicks);
  return { left, width: songShare(shown.endTick, lengthTicks) - left };
}

const barStart = (tick: Tick, ticksPerBar: number) => Math.floor(tick / ticksPerBar) * ticksPerBar;

export function viewFromBar(tick: Tick, inView: View | null, ticksPerBar: number): View | null {
  if (!inView) return null;
  const startTick = barStart(tick, ticksPerBar);
  return { startTick, endTick: startTick + inView.endTick - inView.startTick };
}
