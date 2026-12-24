import type { TickRange } from "./geometry";

export interface OnARow {
  pitch: number;
  over: TickRange;
}

interface Laid<T extends OnARow> {
  laid: T;
  order: number;
}

interface Row<T extends OnARow> {
  byStart: Laid<T>[];
  longest: number;
}

export interface PaintedRows<T extends OnARow> {
  rows: Map<number, Row<T>>;
  count: number;
}

export const nothingPainted = <T extends OnARow>(): PaintedRows<T> => ({ rows: new Map(), count: 0 });

function firstStartingAfter<T extends OnARow>(byStart: readonly Laid<T>[], tick: number): number {
  let low = 0;
  let high = byStart.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if (byStart[middle].laid.over.startTick <= tick) low = middle + 1;
    else high = middle;
  }
  return low;
}

const lengthOf = ({ startTick, endTick }: TickRange) => endTick - startTick;

export function laidOn<T extends OnARow>(painted: PaintedRows<T>, laid: readonly T[]): void {
  for (const one of laid) {
    const row = painted.rows.get(one.pitch) ?? { byStart: [], longest: 0 };
    row.byStart.splice(firstStartingAfter(row.byStart, one.over.startTick), 0, { laid: one, order: painted.count++ });
    row.longest = Math.max(row.longest, lengthOf(one.over));
    painted.rows.set(one.pitch, row);
  }
}

export function paintedUnder<T extends OnARow>(painted: PaintedRows<T>, pitch: number, { startTick, endTick }: TickRange): T[] {
  const row = painted.rows.get(pitch);
  if (!row) return [];
  const from = firstStartingAfter(row.byStart, startTick - row.longest);
  const to = firstStartingAfter(row.byStart, endTick - 1);
  return row.byStart
    .slice(from, to)
    .filter(({ laid }) => laid.over.endTick > startTick)
    .sort((one, other) => one.order - other.order)
    .map(({ laid }) => laid);
}
