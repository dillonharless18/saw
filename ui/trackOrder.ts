export type Step = -1 | 1;

export function withTrackAt<T extends { id: number }>(tracks: readonly T[], trackId: number, place: number): T[] {
  const moving = tracks.find((track) => track.id === trackId);
  if (moving === undefined) return [...tracks];
  const others = tracks.filter((track) => track !== moving);
  return [...others.slice(0, place), moving, ...others.slice(place)];
}

export const gapUnder = (pointerY: number, rowMiddles: readonly number[]): number =>
  rowMiddles.filter((middle) => middle < pointerY).length;

export function placeForGap(gap: number, from: number): number | null {
  if (gap === from || gap === from + 1) return null;
  return gap > from ? gap - 1 : gap;
}

export type DropLine = "above" | "below" | null;

export interface TrackMove {
  from: number;
  gap: number;
}

export function dropLineAt(index: number, move: TrackMove | null, count: number): DropLine {
  if (move === null || placeForGap(move.gap, move.from) === null) return null;
  if (move.gap === index) return "above";
  return move.gap === count && index === count - 1 ? "below" : null;
}

export function oneStepFrom(from: number, step: Step, count: number): number | null {
  const to = from + step;
  return to < 0 || to >= count ? null : to;
}
