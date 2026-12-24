import { clamp, highest, lowest } from "./extent";
import { pitchName } from "./noteText";
import { snapDown, snapNearest, snapUp } from "./snap";

export interface Viewport {
  startTick: number;
  endTick: number;
  rows: Rows;
  width: number;
  height: number;
}

export type Rows =
  | { kind: "semitones"; lowPitch: number; highPitch: number }
  | { kind: "pads"; padPitches: readonly number[]; kitPitches: readonly number[] };

export function semitoneRows(range: PitchRange): Rows {
  return { kind: "semitones", lowPitch: range.lowPitch, highPitch: range.highPitch };
}

type Pitched = { pitch: number };

export function padRows(shown: readonly Pitched[], kit: readonly Pitched[] = shown): Rows {
  return { kind: "pads", padPitches: shown.map((pad) => pad.pitch), kitPitches: kit.map((pad) => pad.pitch) };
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

export function placeSpan(rows: Rows): { low: number; high: number } {
  return rows.kind === "pads" ? { low: 0, high: rows.kitPitches.length - 1 } : { low: rows.lowPitch, high: rows.highPitch };
}

export function placeOf(pitch: number, rows: Rows): number {
  return rows.kind === "pads" ? rows.kitPitches.indexOf(pitch) : pitch;
}

export function pitchAtPlace(place: number, rows: Rows): number | null {
  return rows.kind === "pads" ? (rows.kitPitches[place] ?? null) : place;
}

function placeUnderRow(row: number, rows: Extract<Rows, { kind: "pads" }>): number {
  const nearestRow = clamp(row, 0, rows.padPitches.length - 1);
  return rows.kitPitches.indexOf(rows.padPitches[nearestRow]);
}

export function placesBetween(fromRow: number, toRow: number, rows: Rows): number {
  return rows.kind === "pads" ? placeUnderRow(toRow, rows) - placeUnderRow(fromRow, rows) : toRow - fromRow;
}

export interface NoteLike {
  pitch: number;
  startTick: number;
  durationTicks: number;
}

export type RowMark = "root" | "scale" | "none";

interface RollKey {
  root: number;
  pitchClasses: readonly number[];
}

interface RollPad {
  pitch: number;
  name: string;
}

export function rowInKey(pitch: number, key: RollKey | null): RowMark {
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
  hovered: boolean;
}

function padRow(pad: RollPad): RollRow {
  return { pitch: pad.pitch, label: pad.name, band: "pad", mark: "none", hovered: false };
}

export const keyBand = (pitch: number): "white" | "black" => (BLACK_KEYS.has(pitch % 12) ? "black" : "white");

function keyRow(pitch: number, key: RollKey | null, hovered: boolean): RollRow {
  return {
    pitch,
    label: pitch % 12 === 0 || hovered ? pitchName(pitch) : null,
    band: keyBand(pitch),
    mark: rowInKey(pitch, key),
    hovered,
  };
}

export function rollRows(
  range: PitchRange,
  key: RollKey | null,
  pads: readonly RollPad[] | null,
  hoveredPitch: number | null = null,
): RollRow[] {
  if (pads) return [...pads].reverse().map(padRow);
  const rows: RollRow[] = [];
  for (let pitch = range.highPitch; pitch >= range.lowPitch; pitch--) rows.push(keyRow(pitch, key, pitch === hoveredPitch));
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

export function xToTick(x: number, vp: TimeAxis): number {
  return vp.startTick + (x / vp.width) * (vp.endTick - vp.startTick);
}

export function rowHeight(vp: Viewport): number {
  const { low, high } = rowSpan(vp.rows);
  return vp.height / (high - low + 1);
}

export function pitchToY(pitch: number, vp: Viewport): number {
  return (rowSpan(vp.rows).high - rowOf(pitch, vp.rows)) * rowHeight(vp);
}

export function pitchUnder(point: Point, vp: Viewport): number | null {
  return vp.rows.kind === "semitones" ? pitchAt(pointToCell(point, vp).row, vp.rows) : null;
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

export function rowsFor(pads: readonly Pitched[] | null, range: PitchRange, kit: readonly Pitched[] | null = pads): Rows {
  return pads ? padRows(pads, kit ?? pads) : semitoneRows(range);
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

function isOverNote(point: Point, r: Rect): boolean {
  return point.x >= r.x && point.x <= r.x + r.width && point.y >= r.y && point.y < r.y + r.height;
}

function partUnder(point: Point, r: Rect): Hit<NoteLike>["part"] {
  const handle = Math.min(RESIZE_HANDLE_PX, r.width / 3);
  return point.x >= r.x + r.width - handle ? "end" : "body";
}

export function hitTest<T extends NoteLike>(notes: readonly T[], point: Point, vp: Viewport): Hit<T> | null {
  for (let i = notes.length - 1; i >= 0; i--) {
    const r = noteRect(notes[i], vp);
    if (isOverNote(point, r)) return { note: notes[i], part: partUnder(point, r) };
  }
  return null;
}

export const inGutter = (point: Point) => point.x < 0;

export function padAt<P extends { pitch: number }>(point: Point, vp: Viewport, pads: readonly P[] | null): P | null {
  const pitch = pitchAt(pointToCell(point, vp).row, vp.rows);
  return pads?.find((each) => each.pitch === pitch) ?? null;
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

function markStep(meter: Meter, barsPerLabel: number, pxPerTick: number): number {
  const showBeats = barsPerLabel === 1 && meter.ticksPerBeat * pxPerTick >= MIN_BEAT_TICK_GAP;
  return showBeats ? meter.ticksPerBeat : meter.ticksPerBar;
}

function stepsInView(vp: Viewport, step: number): number[] {
  const ticks: number[] = [];
  for (let tick = snapUp(vp.startTick, step); tick <= vp.endTick; tick += step) ticks.push(tick);
  return ticks;
}

const isOnBar = (tick: number, meter: Meter) => tick % meter.ticksPerBar === 0;

function isUnnumberedBar(tick: number, meter: Meter, barsPerLabel: number): boolean {
  return isOnBar(tick, meter) && (tick / meter.ticksPerBar) % barsPerLabel !== 0;
}

function barNumberAt(tick: number, meter: Meter): number | null {
  return isOnBar(tick, meter) ? tick / meter.ticksPerBar + 1 : null;
}

export function rulerMarks(vp: Viewport, meter: Meter): RulerMark[] {
  const pxPerTick = vp.width / (vp.endTick - vp.startTick);
  const barsPerLabel = barsPerLabelAt(meter, pxPerTick);
  return stepsInView(vp, markStep(meter, barsPerLabel, pxPerTick))
    .filter((tick) => !isUnnumberedBar(tick, meter, barsPerLabel))
    .map((tick) => ({ x: tickToX(tick, vp), bar: barNumberAt(tick, meter) }));
}

export function rulerTick(x: number, vp: Viewport, grid: number): number {
  const snapped = snapNearest(xToTick(x, vp), grid);
  const firstStepInView = snapUp(vp.startTick, grid);
  const lastStepInView = snapUp(vp.endTick, grid) - grid;
  if (firstStepInView > lastStepInView) return vp.startTick;
  return clamp(snapped, firstStepInView, lastStepInView);
}

export interface TickRange {
  startTick: number;
  endTick: number;
}

export function unitsSpanned(fromTick: number, toTick: number, unit: number, lengthTicks: number): TickRange {
  const lastUnitStart = snapUp(lengthTicks, unit) - unit;
  const low = Math.min(fromTick, toTick);
  const high = Math.max(fromTick, toTick);
  const startTick = clamp(snapDown(low, unit), 0, lastUnitStart);
  const endTick = Math.max(snapUp(high, unit), startTick + unit);
  return { startTick, endTick: Math.min(endTick, lengthTicks) };
}

export function sameTickRange(a: TickRange, b: TickRange): boolean {
  return a.startTick === b.startTick && a.endTick === b.endTick;
}

export const byStartTick = (a: Pick<TickRange, "startTick">, b: Pick<TickRange, "startTick">) => a.startTick - b.startTick;

export function overlap(a: TickRange, b: TickRange): TickRange | null {
  const startTick = Math.max(a.startTick, b.startTick);
  const endTick = Math.min(a.endTick, b.endTick);
  return endTick <= startTick ? null : { startTick, endTick };
}

export function reachableTick(tick: number, cycle: TickRange): number {
  return tick < cycle.endTick ? tick : cycle.startTick;
}

export function playRange({ cycleOn, cycleRange, lengthTicks }: { cycleOn: boolean; cycleRange: TickRange; lengthTicks: number }): TickRange {
  return cycleOn ? cycleRange : { startTick: 0, endTick: lengthTicks };
}

export const barLineAtOrBefore = (tick: number, ticksPerBar: number) => Math.floor(tick / ticksPerBar) * ticksPerBar;
