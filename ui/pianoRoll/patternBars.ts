import { barOf } from "./noteText";

const BARS_AT_FIRST = 4;

export interface BarsChosen {
  startBar: number;
  endBar: number;
}

export function barsAtFirst(playheadTick: number, ticksPerBar: number, songBars: number): BarsChosen {
  const startBar = Math.min(barOf(playheadTick, { ticksPerBar }), songBars);
  return { startBar, endBar: Math.min(startBar + BARS_AT_FIRST - 1, songBars) };
}

const barTyped = (typed: string): number | null => (/^\d+$/.test(typed.trim()) ? Number(typed.trim()) : null);

export function barsTyped(from: string, to: string, songBars: number): BarsChosen | null {
  const startBar = barTyped(from);
  const endBar = barTyped(to);
  if (startBar === null || endBar === null) return null;
  return startBar >= 1 && startBar <= endBar && endBar <= songBars ? { startBar, endBar } : null;
}
