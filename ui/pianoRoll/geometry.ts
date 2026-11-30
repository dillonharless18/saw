import { highest, lowest } from "./extent";
import { pitchName } from "./noteText";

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

export type RowMark = "root" | "scale" | "none";

export function rowInKey(pitch: number, key: { root: number; pitchClasses: readonly number[] } | null): RowMark {
  if (!key) return "none";
  const pitchClass = pitch % 12;
  if (pitchClass === key.root) return "root";
  return key.pitchClasses.includes(pitchClass) ? "scale" : "none";
}

export const BLACK_KEYS: ReadonlySet<number> = new Set([1, 3, 6, 8, 10]);

export interface RollRow {
  pitch: number;
  label: string | null;
  band: "white" | "black" | "pad";
  mark: RowMark;
}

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

export interface Point {
  x: number;
  y: number;
}

export function gridPoint(
  event: { clientX: number; clientY: number },
  canvas: Element | null,
  gutter: number,
): Point {
  const rect = canvas?.getBoundingClientRect() ?? { left: 0, top: 0 };
  return { x: event.clientX - rect.left - gutter, y: event.clientY - rect.top };
}

export interface Cell {
  tick: number;
  row: number;
}

export type TimeAxis = Pick<Viewport, "startTick" | "endTick" | "width">;

export function tickToX(tick: number, vp: TimeAxis): number {
  return ((tick - vp.startTick) / (vp.endTick - vp.startTick)) * vp.width;
}

export function xToTick(x: number, vp: Viewport): number {
  return vp.startTick + (x / vp.width) * (vp.endTick - vp.startTick);
}

export function rowHeight(vp: Viewport): number {
  const { low, high } = rowSpan(vp.rows);
  return vp.height / (high - low + 1);
}

export function pitchToY(pitch: number, vp: Viewport): number {
  return (rowSpan(vp.rows).high - rowOf(pitch, vp.rows)) * rowHeight(vp);
}

export function pointToCell(point: Point, vp: Viewport): Cell {
  return {
    tick: Math.floor(xToTick(point.x, vp)),
    row: rowSpan(vp.rows).high - Math.floor(point.y / rowHeight(vp)),
  };
}

export function tickSpan(range: TickRange, axis: TimeAxis): { x: number; width: number } {
  const x = tickToX(range.startTick, axis);
  return { x, width: tickToX(range.endTick, axis) - x };
}

export function noteRect(note: NoteLike, vp: Viewport): Rect {
  const { x, width } = tickSpan({ startTick: note.startTick, endTick: note.startTick + note.durationTicks }, vp);
  return { x, y: pitchToY(note.pitch, vp), width, height: rowHeight(vp) };
}

const PITCH_MARGIN = 2;
const MIN_ROWS = 24;
const C3_TO_B4: PitchRange = { lowPitch: 48, highPitch: 71 };

export interface PitchRange {
  lowPitch: number;
  highPitch: number;
}

function fitPitchRange(notes: readonly NoteLike[], home: PitchRange = C3_TO_B4): PitchRange {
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

export function fitViewport(
  notes: readonly NoteLike[],
  range: { startTick: number; endTick: number },
  size: { width: number; height: number },
): Viewport {
  return { ...range, rows: semitoneRows(fitPitchRange(notes)), ...size };
}

export function stablePitchRange(shown: PitchRange | null, notes: readonly NoteLike[], home?: PitchRange | null): PitchRange {
  if (!shown) return fitPitchRange(notes, home ?? undefined);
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

const RESIZE_HANDLE_PX = 6;

export interface Hit<T> {
  note: T;
  part: "body" | "end";
}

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

const PENCIL_SVG =
  "<svg xmlns='http://www.w3.org/2000/svg' width='20' height='20' viewBox='0 0 20 20'>" +
  "<path d='M2 18l1.5-5L14 2.5l3.5 3.5L7 16.5z' fill='white' stroke='black' stroke-width='1.2' stroke-linejoin='round'/>" +
  "<path d='M2 18l1.5-5 3.5 3.5z' fill='black'/></svg>";

export const PENCIL_CURSOR = `url("data:image/svg+xml,${encodeURIComponent(PENCIL_SVG)}") 2 18, crosshair` as const;

export type Cursor = "pointer" | "default" | "crosshair" | "ew-resize" | "grab" | typeof PENCIL_CURSOR;

export function cursorAt(
  point: Point,
  notes: readonly NoteLike[],
  vp: Viewport,
  pads: readonly { pitch: number }[] | null,
  pencil: boolean,
): Cursor {
  if (inGutter(point)) return pads ? "pointer" : "default";
  const hit = hitTest(notes, point, vp);
  if (!hit) return pencil ? PENCIL_CURSOR : "crosshair";
  return hit.part === "end" ? "ew-resize" : "grab";
}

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

export interface Meter {
  ticksPerBeat: number;
  ticksPerBar: number;
}

export interface RulerMark {
  x: number;
  bar: number | null;
}

const MIN_BAR_LABEL_GAP = 28;
const MIN_BEAT_TICK_GAP = 6;

function barsPerLabelAt(meter: Meter, pxPerTick: number): number {
  let barsPerLabel = 1;
  while (barsPerLabel * meter.ticksPerBar * pxPerTick < MIN_BAR_LABEL_GAP) barsPerLabel *= 2;
  return barsPerLabel;
}

export function rulerMarks(vp: Viewport, meter: Meter): RulerMark[] {
  const pxPerTick = vp.width / (vp.endTick - vp.startTick);
  const barsPerLabel = barsPerLabelAt(meter, pxPerTick);
  const showBeats = barsPerLabel === 1 && meter.ticksPerBeat * pxPerTick >= MIN_BEAT_TICK_GAP;
  const step = showBeats ? meter.ticksPerBeat : meter.ticksPerBar;
  const marks: RulerMark[] = [];
  for (let tick = Math.ceil(vp.startTick / step) * step; tick <= vp.endTick; tick += step) {
    const onBar = tick % meter.ticksPerBar === 0;
    const barIndex = tick / meter.ticksPerBar;
    if (onBar && barIndex % barsPerLabel !== 0) continue;
    marks.push({ x: tickToX(tick, vp), bar: onBar ? barIndex + 1 : null });
  }
  return marks;
}

export function rulerTick(x: number, vp: Viewport, grid: number): number {
  const snapped = Math.round(xToTick(x, vp) / grid) * grid;
  const firstStepInView = Math.ceil(vp.startTick / grid) * grid;
  const lastStepInView = Math.ceil(vp.endTick / grid) * grid - grid;
  if (firstStepInView > lastStepInView) return vp.startTick;
  return Math.min(Math.max(snapped, firstStepInView), lastStepInView);
}

export interface TickRange {
  startTick: number;
  endTick: number;
}

export function cycleFromDrag(fromTick: number, toTick: number, unit: number, lengthTicks: number): TickRange {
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

export function overlap(a: TickRange, b: TickRange): TickRange | null {
  const startTick = Math.max(a.startTick, b.startTick);
  const endTick = Math.min(a.endTick, b.endTick);
  return endTick <= startTick ? null : { startTick, endTick };
}

export function reachableTick(tick: number, cycle: TickRange): number {
  return tick < cycle.endTick ? tick : cycle.startTick;
}
