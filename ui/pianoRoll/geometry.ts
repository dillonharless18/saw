// Piano-roll geometry: maps musical time and pitch to pixels.
// Pure functions, shared by drawing and hit-testing.

/** The visible window of the piano roll and its size in pixels. */
export interface Viewport {
  startTick: number;
  endTick: number;
  /** Lowest and highest visible pitches, inclusive. */
  lowPitch: number;
  highPitch: number;
  width: number;
  height: number;
}

export interface NoteLike {
  pitch: number;
  startTick: number;
  durationTicks: number;
}

export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** A point in grid pixels (the key gutter already subtracted). */
export interface Point {
  x: number;
  y: number;
}

/** A tick and pitch under the pointer (see `pointToCell`). */
export interface Cell {
  tick: number;
  pitch: number;
}

export function tickToX(tick: number, vp: Viewport): number {
  return ((tick - vp.startTick) / (vp.endTick - vp.startTick)) * vp.width;
}

export function rowHeight(vp: Viewport): number {
  return vp.height / (vp.highPitch - vp.lowPitch + 1);
}

/** Top edge of a pitch's row. */
export function pitchToY(pitch: number, vp: Viewport): number {
  return (vp.highPitch - pitch) * rowHeight(vp);
}

/** The tick (rounded down) and pitch row under a point. */
export function pointToCell(point: Point, vp: Viewport): Cell {
  const tick = vp.startTick + (point.x / vp.width) * (vp.endTick - vp.startTick);
  return {
    tick: Math.floor(tick),
    pitch: vp.highPitch - Math.floor(point.y / rowHeight(vp)),
  };
}

export function noteRect(note: NoteLike, vp: Viewport): Rect {
  const x = tickToX(note.startTick, vp);
  return {
    x,
    y: pitchToY(note.pitch, vp),
    width: tickToX(note.startTick + note.durationTicks, vp) - x,
    height: rowHeight(vp),
  };
}

const PITCH_MARGIN = 2;
const MIN_ROWS = 24;
/** Shown when there are no notes: C3–B4. */
const EMPTY_RANGE = { low: 48, high: 71 };

export interface PitchRange {
  lowPitch: number;
  highPitch: number;
}

/** Every note's pitch with margin, at least two octaves tall. */
function fitPitchRange(notes: readonly NoteLike[]): PitchRange {
  let low = EMPTY_RANGE.low;
  let high = EMPTY_RANGE.high;
  if (notes.length > 0) {
    low = Math.min(...notes.map((n) => n.pitch)) - PITCH_MARGIN;
    high = Math.max(...notes.map((n) => n.pitch)) + PITCH_MARGIN;
  }
  const extra = MIN_ROWS - (high - low + 1);
  if (extra > 0) {
    low -= Math.floor(extra / 2);
    high += Math.ceil(extra / 2);
  }
  return { lowPitch: low, highPitch: high };
}

/** A view of `range` that shows every note with margin, at least two octaves tall. */
export function fitViewport(
  notes: readonly NoteLike[],
  range: { startTick: number; endTick: number },
  size: { width: number; height: number },
): Viewport {
  return { ...range, ...fitPitchRange(notes), ...size };
}

/**
 * The pitch range to show after an edit: the one already `shown` while every
 * note fits in it, so rows don't jump under the pointer; widened with margin
 * to reach any note outside it; fitted afresh when nothing is shown yet.
 */
export function stablePitchRange(shown: PitchRange | null, notes: readonly NoteLike[]): PitchRange {
  if (!shown) return fitPitchRange(notes);
  const pitches = notes.map((n) => n.pitch);
  const lowest = Math.min(...pitches);
  const highest = Math.max(...pitches);
  return {
    lowPitch: lowest < shown.lowPitch ? lowest - PITCH_MARGIN : shown.lowPitch,
    highPitch: highest > shown.highPitch ? highest + PITCH_MARGIN : shown.highPitch,
  };
}

/** Widest the resize handle at a note's right edge gets, in pixels. */
const RESIZE_HANDLE_PX = 6;

export interface Hit<T> {
  note: T;
  /** "end" is the resize handle at the right edge. */
  part: "body" | "end";
}

/** The note under a point, topmost (last drawn) first, or null for empty grid. */
export function hitTest<T extends NoteLike>(notes: readonly T[], point: Point, vp: Viewport): Hit<T> | null {
  for (let i = notes.length - 1; i >= 0; i--) {
    const r = noteRect(notes[i], vp);
    const inside = point.x >= r.x && point.x <= r.x + r.width && point.y >= r.y && point.y < r.y + r.height;
    if (!inside) continue;
    const handle = Math.min(RESIZE_HANDLE_PX, r.width / 3);
    return { note: notes[i], part: point.x >= r.x + r.width - handle ? "end" : "body" };
  }
  return null;
}

/** Notes overlapping the box spanned by two corner points, in their original order. */
export function notesInBox<T extends NoteLike>(notes: readonly T[], a: Point, b: Point, vp: Viewport): T[] {
  const left = Math.min(a.x, b.x);
  const right = Math.max(a.x, b.x);
  const top = Math.min(a.y, b.y);
  const bottom = Math.max(a.y, b.y);
  return notes.filter((n) => {
    const r = noteRect(n, vp);
    return r.x <= right && r.x + r.width >= left && r.y <= bottom && r.y + r.height >= top;
  });
}
