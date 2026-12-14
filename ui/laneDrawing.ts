import type { Curve } from "./automation";
import { dotAt, type DragView } from "./automationLane";
import type { CurvePoint } from "./bridge";

export type LaneTool = "pointer" | "pencil" | "line";

export const LANE_TOOLS: readonly LaneTool[] = ["pointer", "pencil", "line"];

export interface ToolWords {
  name: string;
  title: string;
}

export const TOOL_WORDS: Readonly<Record<LaneTool, ToolWords>> = {
  pointer: { name: "Pointer", title: "Pointer: click to add a point, drag a point to move it, drag across empty lane to choose points" },
  pencil: { name: "Pencil", title: "Pencil: drag to draw freehand; the drawing replaces the points under it (hold Option not to snap)" },
  line: { name: "Line", title: "Line: drag to draw a straight ramp; it replaces the points under it (hold Option not to snap)" },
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

export interface Drawn {
  stroke: Stroke;
  points: CurvePoint[];
}

export function drawnTo(tool: LaneTool, start: CurvePoint, stroke: Stroke, at: CurvePoint, scale: LaneScale): Drawn {
  if (tool === "line") return { stroke, points: lineDrawn(start, at) };
  const extended = strokeExtended(stroke, at);
  return { stroke: extended, points: thinned(extended.points, scale) };
}

export function drawnOver(curve: Curve, drawn: readonly CurvePoint[]): CurvePoint[] {
  if (drawn.length === 0) return [...curve];
  const first = drawn[0].tick;
  const last = drawn[drawn.length - 1].tick;
  return [...curve.filter((point) => point.tick < first), ...drawn, ...curve.filter((point) => point.tick > last)];
}
