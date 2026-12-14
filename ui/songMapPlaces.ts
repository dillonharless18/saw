import type { Tick } from "./bridge";
import { wholeSongInPercent } from "./pianoRoll/clipBlocks";
import { overlap, tickSpan, tickToX, type TickRange } from "./pianoRoll/geometry";

export interface SongSpan {
  left: number;
  width: number;
}

export const songShare = (tick: Tick, lengthTicks: Tick) => tickToX(Math.min(tick, lengthTicks), wholeSongInPercent(lengthTicks));

export function songSpan(range: TickRange, lengthTicks: Tick): SongSpan | null {
  const song = wholeSongInPercent(lengthTicks);
  const shown = overlap(range, song);
  if (!shown) return null;
  const { x: left, width } = tickSpan(shown, song);
  return { left, width };
}
