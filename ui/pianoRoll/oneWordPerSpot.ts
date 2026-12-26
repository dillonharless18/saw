import { laidOn, nothingPainted, paintedUnder, type OnARow } from "./paintedRows";

export type WordSpot = OnARow | null;

const written = (spots: readonly WordSpot[]): OnARow[] => spots.filter((spot) => spot !== null);

export function sharingASpot(spots: readonly WordSpot[], others: readonly WordSpot[]): boolean[] {
  const painted = nothingPainted<OnARow>();
  laidOn(painted, written(others));
  return spots.map((spot) => spot !== null && paintedUnder(painted, spot.pitch, spot.over).length > 0);
}

export const withoutWordsWhere = <P extends { lyric: unknown }>(paints: readonly P[], leftOut: readonly boolean[]): P[] =>
  paints.map((paint, place) => (leftOut[place] ? { ...paint, lyric: null } : paint));
