// Piano-roll geometry: maps musical time and pitch to pixels.
// Pure functions, shared by drawing and (in ticket 03) hit-testing.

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

/** A view of `range` that shows every note with margin, at least two octaves tall. */
export function fitViewport(
  notes: readonly NoteLike[],
  range: { startTick: number; endTick: number },
  size: { width: number; height: number },
): Viewport {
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
  return { ...range, lowPitch: low, highPitch: high, ...size };
}
