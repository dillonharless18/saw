import { MOST_POINTS, type Curve } from "./automation";
import { dotAt, valueFixed, written, type DragView, type LaneEdit, type LaneKind } from "./automationLane";
import type { CurvePoint, Tick } from "./bridge";

export type LaneTool = "pointer" | "pencil" | "line" | "shape";

export const LANE_TOOLS: readonly LaneTool[] = ["pointer", "pencil", "line", "shape"];

export type ShapeKind = "square" | "triangle" | "sine" | "saw";

export const SHAPES: readonly ShapeKind[] = ["square", "triangle", "sine", "saw"];

export interface ChoiceWords {
  name: string;
  title: string;
}

export const TOOL_WORDS: Readonly<Record<LaneTool, ChoiceWords>> = {
  pointer: { name: "Pointer", title: "Pointer: click to add a point, drag a point to move it, drag across empty lane to choose points" },
  pencil: { name: "Pencil", title: "Pencil: drag to draw freehand; the drawing replaces the points under it (hold Option not to snap)" },
  line: { name: "Line", title: "Line: drag to draw a straight ramp; it replaces the points under it (hold Option not to snap)" },
  shape: {
    name: "Shape",
    title: "Shape: drag across to draw the picked shape, one cycle per grid step; drag up or down to set its height around where you pressed; it replaces the points under it (hold Option not to snap)",
  },
};

export const SHAPE_WORDS: Readonly<Record<ShapeKind, ChoiceWords>> = {
  square: { name: "Square", title: "Square: high for half of each grid step and low for the other half, with instant jumps between" },
  triangle: { name: "Triangle", title: "Triangle: straight ramps up and down, one peak and one dip each grid step" },
  sine: { name: "Sine", title: "Sine: a smooth wave, one peak and one dip each grid step" },
  saw: { name: "Saw", title: "Saw: a ramp up across each grid step, then an instant jump back down" },
};

export const draws = (tool: LaneTool) => tool !== "pointer";

export interface Stroke {
  points: CurvePoint[];
  last: CurvePoint;
}

export const strokeStarted = (at: CurvePoint): Stroke => ({ points: [at], last: at });

export function strokeExtended({ points, last }: Stroke, at: CurvePoint): Stroke {
  const low = Math.min(last.tick, at.tick);
  const high = Math.max(last.tick, at.tick);
  const paintedOver = (point: CurvePoint) => point.tick === at.tick || (point.tick > low && point.tick < high);
  const kept = points.filter((point) => !paintedOver(point));
  const place = kept.findIndex((point) => point.tick > at.tick);
  const before = place === -1 ? kept : kept.slice(0, place);
  const after = place === -1 ? [] : kept.slice(place);
  return { points: [...before, at, ...after], last: at };
}

export type LaneScale = Pick<DragView, "axis" | "kind" | "height">;

export const THIN_PX = 1.5;

interface Placed {
  point: CurvePoint;
  x: number;
  y: number;
}

const heightOffTheRamp = (from: Placed, to: Placed, at: Placed) => Math.abs(at.y - (from.y + ((to.y - from.y) * (at.x - from.x)) / (to.x - from.x || 1)));

function farthestFromTheRamp(placed: readonly Placed[]): { place: number; off: number } {
  const from = placed[0];
  const to = placed[placed.length - 1];
  return placed
    .slice(1, -1)
    .map((at, inner) => ({ place: inner + 1, off: heightOffTheRamp(from, to, at) }))
    .reduce((far, each) => (each.off > far.off ? each : far), { place: -1, off: 0 });
}

function keptOf(placed: readonly Placed[]): Placed[] {
  if (placed.length <= 2) return [...placed];
  const { place, off } = farthestFromTheRamp(placed);
  if (place === -1 || off <= THIN_PX) return [placed[0], placed[placed.length - 1]];
  return [...keptOf(placed.slice(0, place + 1)), ...keptOf(placed.slice(place)).slice(1)];
}

export function thinned(points: readonly CurvePoint[], { axis, kind, height }: LaneScale): CurvePoint[] {
  return keptOf(points.map((point) => ({ point, ...dotAt(point, axis, kind, height) }))).map(({ point }) => point);
}

export function lineDrawn(press: CurvePoint, release: CurvePoint): CurvePoint[] {
  if (press.tick === release.tick) return press.value === release.value ? [press] : [press, release];
  return press.tick < release.tick ? [press, release] : [release, press];
}

interface CyclePoint {
  phase: number;
  level: number;
}

const SINE_STEPS = 16;

const CYCLES: Readonly<Record<ShapeKind, readonly CyclePoint[]>> = {
  square: [
    { phase: 0, level: 1 },
    { phase: 0.5, level: 1 },
    { phase: 0.5, level: -1 },
    { phase: 1, level: -1 },
  ],
  triangle: [
    { phase: 0, level: 0 },
    { phase: 0.25, level: 1 },
    { phase: 0.75, level: -1 },
    { phase: 1, level: 0 },
  ],
  sine: Array.from({ length: SINE_STEPS + 1 }, (_, step) => ({ phase: step / SINE_STEPS, level: Math.sin((2 * Math.PI * step) / SINE_STEPS) })),
  saw: [
    { phase: 0, level: -1 },
    { phase: 1, level: 1 },
  ],
};

interface Timed {
  tick: number;
  level: number;
}

function cyclePointsAcross(shape: ShapeKind, from: Tick, to: Tick, cycle: Tick): Timed[] {
  const cycles = Math.ceil((to - from) / cycle);
  const all = Array.from({ length: cycles }, (_, each) => CYCLES[shape].map(({ phase, level }) => ({ tick: from + (each + phase) * cycle, level }))).flat();
  const past = all.findIndex(({ tick }) => tick > to);
  if (past === -1) return all;
  const [before, after] = [all[past - 1], all[past]];
  const level = before.level + ((after.level - before.level) * (to - before.tick)) / (after.tick - before.tick);
  return [...all.slice(0, past), { tick: to, level }];
}

function byMoment(points: readonly CurvePoint[]): CurvePoint[][] {
  const starts = points.flatMap((point, place) => (place === 0 || points[place - 1].tick !== point.tick ? [place] : []));
  return starts.map((start, each) => points.slice(start, starts[each + 1] ?? points.length));
}

const atMostTwoAMoment = (points: readonly CurvePoint[]): CurvePoint[] =>
  byMoment(points).flatMap((run) => {
    const [first, last] = [run[0], run[run.length - 1]];
    return first.value === last.value ? [first] : [first, last];
  });

export function shapeDrawn(shape: ShapeKind, press: CurvePoint, at: CurvePoint, cycle: Tick, kind: LaneKind): CurvePoint[] {
  const from = Math.min(press.tick, at.tick);
  const to = Math.max(press.tick, at.tick);
  if (from === to) return [];
  const middle = press.value;
  const height = at.value - press.value;
  if (height === 0) return [{ tick: from, value: middle }, { tick: to, value: middle }];
  const points = cyclePointsAcross(shape, from, to, cycle).map(({ tick, level }) => ({ tick: Math.round(tick), value: valueFixed(middle + height * level, kind) }));
  return atMostTwoAMoment(points);
}

export interface Pen {
  tool: LaneTool;
  shape: ShapeKind;
  cycle: Tick;
}

export interface Drawn {
  stroke: Stroke;
  points: CurvePoint[];
}

export function drawnTo({ tool, shape, cycle }: Pen, start: CurvePoint, stroke: Stroke, at: CurvePoint, scale: LaneScale): Drawn {
  if (tool === "line") return { stroke, points: lineDrawn(start, at) };
  if (tool === "shape") return { stroke, points: shapeDrawn(shape, start, at, cycle, scale.kind) };
  const extended = strokeExtended(stroke, at);
  return { stroke: extended, points: thinned(extended.points, scale) };
}

export function drawnOver(curve: Curve, drawn: readonly CurvePoint[]): CurvePoint[] {
  if (drawn.length === 0) return [...curve];
  const first = drawn[0].tick;
  const last = drawn[drawn.length - 1].tick;
  return [...curve.filter((point) => point.tick < first), ...drawn, ...curve.filter((point) => point.tick > last)];
}

const TOO_MANY_POINTS = `A curve holds at most ${MOST_POINTS.toLocaleString("en-US")} points. Draw over a shorter stretch, or on a coarser grid.`;

export const drawingSent = (curve: Curve, drawn: readonly CurvePoint[]): LaneEdit | null =>
  drawnOver(curve, drawn).length > MOST_POINTS ? { type: "refused", words: TOO_MANY_POINTS } : written(drawn);
