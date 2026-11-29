// Piano-roll geometry: maps musical time and pitch to pixels.
// Pure functions, shared by drawing and hit-testing.

import { highest, lowest } from "./extent";
import { pitchName } from "./noteText";

/** The visible window of the piano roll and its size in pixels. */
export interface Viewport {
  startTick: number;
  endTick: number;
  rows: Rows;
  width: number;
  height: number;
}

export type Rows =
  | { kind: "semitones"; lowPitch: number; highPitch: number }
  | { kind: "pads"; padPitches: readonly number[] };

export function semitoneRows(range: PitchRange): Rows {
  return { kind: "semitones", lowPitch: range.lowPitch, highPitch: range.highPitch };
}

export function padRows(pads: readonly { pitch: number }[]): Rows {
  return { kind: "pads", padPitches: pads.map((pad) => pad.pitch) };
}

export function rowSpan(rows: Rows): { low: number; high: number } {
  return rows.kind === "pads" ? { low: 0, high: rows.padPitches.length - 1 } : { low: rows.lowPitch, high: rows.highPitch };
}

export function rowOf(pitch: number, rows: Rows): number {
  return rows.kind === "pads" ? rows.padPitches.indexOf(pitch) : pitch;
}

export function pitchAt(row: number, rows: Rows): number | null {
  return rows.kind === "pads" ? (rows.padPitches[row] ?? null) : row;
}

export interface NoteLike {
  pitch: number;
  startTick: number;
  durationTicks: number;
}

/** How a key marks a row of the roll: its root, another note of its scale, or not at all. */
export type RowMark = "root" | "scale" | "none";

/** How `key` marks the row of `pitch`, in whatever octave. No key marks nothing. */
export function rowInKey(pitch: number, key: { root: number; pitchClasses: readonly number[] } | null): RowMark {
  if (!key) return "none";
  const pitchClass = pitch % 12;
  if (pitchClass === key.root) return "root";
  return key.pitchClasses.includes(pitchClass) ? "scale" : "none";
}

/** The black keys of a piano, as notes of the octave counted from C. */
export const BLACK_KEYS: ReadonlySet<number> = new Set([1, 3, 6, 8, 10]);

/** One row of the roll, as it is drawn. */
export interface RollRow {
  pitch: number;
  /** What is written in the gutter beside it, if anything. */
  label: string | null;
  /** How the row is shaded: as a white or a black piano key, or as a drum pad. */
  band: "white" | "black" | "pad";
  /** How the project's key marks it. */
  mark: RowMark;
}

/**
 * The rows of the roll, from the top. With `pads` (a drum track) they are
 * the pads, each named, and the project's key marks none of them: a pad is
 * no pitch. Otherwise they are the piano's keys over `range`, named at each
 * C and marked by `key`.
 */
export function rollRows(
  range: PitchRange,
  key: { root: number; pitchClasses: readonly number[] } | null,
  pads: readonly { pitch: number; name: string }[] | null,
): RollRow[] {
  if (pads) {
    return [...pads].reverse().map((pad) => ({ pitch: pad.pitch, label: pad.name, band: "pad", mark: "none" }));
  }
  const rows: RollRow[] = [];
  for (let pitch = range.highPitch; pitch >= range.lowPitch; pitch--) {
    rows.push({
      pitch,
      label: pitch % 12 === 0 ? pitchName(pitch) : null,
      band: BLACK_KEYS.has(pitch % 12) ? "black" : "white",
      mark: rowInKey(pitch, key),
    });
  }
  return rows;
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

/**
 * Where a pointer event is on a canvas, in grid pixels: `gutter` is the width
 * of the key gutter to the left of the grid, so left of 0 is over the gutter.
 */
export function gridPoint(
  event: { clientX: number; clientY: number },
  canvas: Element | null,
  gutter: number,
): Point {
  const rect = canvas?.getBoundingClientRect() ?? { left: 0, top: 0 };
  return { x: event.clientX - rect.left - gutter, y: event.clientY - rect.top };
}

/** A tick and row under the pointer (see `pointToCell`). */
export interface Cell {
  tick: number;
  row: number;
}

export function tickToX(tick: number, vp: Viewport): number {
  return ((tick - vp.startTick) / (vp.endTick - vp.startTick)) * vp.width;
}

/** The tick at a grid x (not rounded; may lie outside the view). */
export function xToTick(x: number, vp: Viewport): number {
  return vp.startTick + (x / vp.width) * (vp.endTick - vp.startTick);
}

export function rowHeight(vp: Viewport): number {
  const { low, high } = rowSpan(vp.rows);
  return vp.height / (high - low + 1);
}

/** Top edge of a pitch's row. */
export function pitchToY(pitch: number, vp: Viewport): number {
  return (rowSpan(vp.rows).high - rowOf(pitch, vp.rows)) * rowHeight(vp);
}

/** The tick (rounded down) and row under a point. */
export function pointToCell(point: Point, vp: Viewport): Cell {
  return {
    tick: Math.floor(xToTick(point.x, vp)),
    row: rowSpan(vp.rows).high - Math.floor(point.y / rowHeight(vp)),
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
/** Shown when there are no notes and no sound has said where it sits (each of the core's does): C3–B4. */
const EMPTY_RANGE: PitchRange = { lowPitch: 48, highPitch: 71 };

export interface PitchRange {
  lowPitch: number;
  highPitch: number;
}

/** Every note's pitch with margin, at least two octaves tall; `home` when there are no notes. */
function fitPitchRange(notes: readonly NoteLike[], home: PitchRange = EMPTY_RANGE): PitchRange {
  let low = home.lowPitch;
  let high = home.highPitch;
  if (notes.length > 0) {
    low = lowest(notes.map((n) => n.pitch)) - PITCH_MARGIN;
    high = highest(notes.map((n) => n.pitch)) + PITCH_MARGIN;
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
  return { ...range, rows: semitoneRows(fitPitchRange(notes)), ...size };
}

/**
 * The pitch range to show after an edit: the one already `shown` while every
 * note fits in it, so rows don't jump under the pointer; widened with margin
 * to reach any note outside it; fitted afresh when nothing is shown yet
 * (to `home`, where the track's sound sits, if there are no notes).
 */
export function stablePitchRange(shown: PitchRange | null, notes: readonly NoteLike[], home?: PitchRange): PitchRange {
  if (!shown) return fitPitchRange(notes, home);
  const pitches = notes.map((n) => n.pitch);
  const low = lowest(pitches);
  const high = highest(pitches);
  return {
    lowPitch: low < shown.lowPitch ? low - PITCH_MARGIN : shown.lowPitch,
    highPitch: high > shown.highPitch ? high + PITCH_MARGIN : shown.highPitch,
  };
}

export function samePitchRange(a: PitchRange | null, b: PitchRange | null): boolean {
  return a?.lowPitch === b?.lowPitch && a?.highPitch === b?.highPitch;
}

export function firstPitchRange(notes: readonly NoteLike[], home: PitchRange | null, onPads: boolean): PitchRange {
  return stablePitchRange(null, onPads ? [] : notes, home ?? undefined);
}

export function nextPitchRange(
  shown: PitchRange,
  notes: readonly NoteLike[],
  home: PitchRange | null,
  onPads: boolean,
  refit: boolean,
): PitchRange {
  if (onPads) return shown;
  return stablePitchRange(refit ? null : shown, notes, home ?? undefined);
}

export function rowsFor(pads: readonly { pitch: number }[] | null, range: PitchRange): Rows {
  return pads ? padRows(pads) : semitoneRows(range);
}

export function viewportOf(
  view: { startTick: number; endTick: number },
  rows: Rows,
  size: { width: number; height: number },
  gutter: number,
): Viewport | null {
  if (size.width <= gutter || size.height <= 0) return null;
  return { startTick: view.startTick, endTick: view.endTick, rows, width: size.width - gutter, height: size.height };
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

export const inGutter = (point: Point) => point.x < 0;

export function padAt<P extends { pitch: number }>(point: Point, vp: Viewport, pads: readonly P[] | null): P | null {
  const pitch = pitchAt(pointToCell(point, vp).row, vp.rows);
  return pads?.find((each) => each.pitch === pitch) ?? null;
}

export type Cursor = "pointer" | "default" | "crosshair" | "ew-resize" | "grab";

export function cursorAt(point: Point, notes: readonly NoteLike[], vp: Viewport, stepGrid: boolean): Cursor {
  if (inGutter(point)) return stepGrid ? "pointer" : "default";
  const hit = hitTest(notes, point, vp);
  if (!hit) return "crosshair";
  return hit.part === "end" ? "ew-resize" : "grab";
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

/** How a project counts time (from `ProjectView`). */
export interface Meter {
  ticksPerBeat: number;
  ticksPerBar: number;
}

/** A line on the ruler: a numbered bar line, or (with `bar` null) a beat tick. */
export interface RulerMark {
  x: number;
  bar: number | null;
}

/** Bar numbers closer together than this (px) are thinned out. */
const MIN_BAR_LABEL_GAP = 28;
/** Beat ticks closer together than this (px) are left out. */
const MIN_BEAT_TICK_GAP = 6;

/**
 * What the ruler shows across the view: a number at bar lines (every bar, or
 * every 2nd, 4th, 8th… when bars are narrow) and a tick at the beats between
 * (when there is room).
 */
export function rulerMarks(vp: Viewport, meter: Meter): RulerMark[] {
  const pxPerTick = vp.width / (vp.endTick - vp.startTick);
  let barsPerLabel = 1;
  while (barsPerLabel * meter.ticksPerBar * pxPerTick < MIN_BAR_LABEL_GAP) barsPerLabel *= 2;
  const showBeats = barsPerLabel === 1 && meter.ticksPerBeat * pxPerTick >= MIN_BEAT_TICK_GAP;

  const marks: RulerMark[] = [];
  const step = showBeats ? meter.ticksPerBeat : meter.ticksPerBar;
  const first = Math.ceil(vp.startTick / step) * step;
  for (let tick = first; tick <= vp.endTick; tick += step) {
    const onBar = tick % meter.ticksPerBar === 0;
    const barIndex = tick / meter.ticksPerBar;
    if (onBar && barIndex % barsPerLabel !== 0) continue;
    marks.push({ x: tickToX(tick, vp), bar: onBar ? barIndex + 1 : null });
  }
  return marks;
}

/** The tick a click on the ruler means: the grid step nearest `x`, kept inside the view. */
export function rulerTick(x: number, vp: Viewport, grid: number): number {
  const snapped = Math.round(xToTick(x, vp) / grid) * grid;
  // The first and last grid steps in view (a scrolled view need not start on one).
  const first = Math.ceil(vp.startTick / grid) * grid;
  const last = Math.ceil(vp.endTick / grid) * grid - grid;
  // With no grid step in view at all, the view's start is the best there is.
  if (first > last) return vp.startTick;
  return Math.min(Math.max(snapped, first), last);
}

export interface TickRange {
  startTick: number;
  endTick: number;
}

/**
 * The loop a drag along the ruler means: every `unit` (a bar, or a beat) the
 * drag touched between the ticks it began and ended at, in either order.
 * Always at least one unit, and always inside a project `lengthTicks` long.
 */
export function loopFromDrag(fromTick: number, toTick: number, unit: number, lengthTicks: number): TickRange {
  const lastUnitStart = Math.ceil(lengthTicks / unit) * unit - unit;
  const low = Math.min(fromTick, toTick);
  const high = Math.max(fromTick, toTick);
  const startTick = Math.min(Math.max(Math.floor(low / unit) * unit, 0), lastUnitStart);
  const endTick = Math.max(Math.ceil(high / unit) * unit, startTick + unit);
  return { startTick, endTick: Math.min(endTick, lengthTicks) };
}

export function sameTickRange(a: TickRange, b: TickRange): boolean {
  return a.startTick === b.startTick && a.endTick === b.endTick;
}

export function reachableTick(tick: number, loop: TickRange): number {
  return tick < loop.endTick ? tick : loop.startTick;
}
