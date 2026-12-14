import { keptBend, type Curve } from "./automation";
import {
  DELETING_KEYS,
  GRID_STEPS_SIDEWAYS,
  LANES,
  MOST_POINTS_AT_ONCE,
  STEPS_UPWARDS,
  STEPS_WITH_SHIFT,
  dotAt,
  laneTick,
  lanePoints,
  pointNamed,
  valueAtY,
  valueFixed,
  type DragView,
  type LaneKind,
  type LanePoint,
  type LaneSetting,
  type LinePoint,
  type NudgeRoom,
  type PointId,
  type PointKey,
} from "./automationLane";
import type { CurveEdit, CurvePoint, Tick } from "./bridge";
import { clamp } from "./pianoRoll/extent";
import type { TimeAxis } from "./pianoRoll/geometry";

export type Selection = readonly PointId[];

export const NOTHING_CHOSEN: Selection = [];

const idOf = ({ tick, which }: PointId): PointId => ({ tick, which });

const same = (a: PointId, b: PointId) => a.tick === b.tick && a.which === b.which;

export const isSelected = (selection: Selection, point: PointId) => selection.some((each) => same(each, point));

export const selectionToggled = (selection: Selection, point: PointId): Selection =>
  isSelected(selection, point) ? selection.filter((each) => !same(each, point)) : [...selection, idOf(point)];

export const selectionJoined = (selection: Selection, more: Selection): Selection => [...selection, ...more.filter((point) => !isSelected(selection, point))];

export interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

export const boxAround = (a: LinePoint, b: LinePoint): Box => ({
  left: Math.min(a.x, b.x),
  top: Math.min(a.y, b.y),
  right: Math.max(a.x, b.x),
  bottom: Math.max(a.y, b.y),
});

const inside = ({ x, y }: LinePoint, box: Box) => x >= box.left && x <= box.right && y >= box.top && y <= box.bottom;

export const pointsInBox = (curve: Curve, box: Box, axis: TimeAxis, kind: LaneKind, height: number): Selection =>
  lanePoints(curve)
    .filter((point) => inside(dotAt(point, axis, kind, height), box))
    .map(idOf);

interface Marked {
  point: LanePoint;
  chosen: boolean;
}

const marked = (curve: Curve, selection: Selection): Marked[] => lanePoints(curve).map((point) => ({ point, chosen: isSelected(selection, point) }));

const chosenPoints = (curve: Curve, selection: Selection) => marked(curve, selection).filter(({ chosen }) => chosen).map(({ point }) => point);

export interface Room {
  low: number;
  high: number;
}

const countAt = (points: readonly Marked[], tick: Tick, chosen: boolean) => points.filter((each) => each.point.tick === tick && each.chosen === chosen).length;

const tickAwayIfCrowded = (points: readonly Marked[], neighbour: Tick, from: Tick) =>
  countAt(points, neighbour, false) + countAt(points, from, true) > MOST_POINTS_AT_ONCE ? 1 : 0;

function roomOfOne(points: readonly Marked[], place: number, lengthTicks: Tick): Room {
  const { tick } = points[place].point;
  const before = points[place - 1];
  const after = points[place + 1];
  const low = before && !before.chosen ? before.point.tick - tick + tickAwayIfCrowded(points, before.point.tick, tick) : 0 - tick;
  const high = after && !after.chosen ? after.point.tick - tick - tickAwayIfCrowded(points, after.point.tick, tick) : lengthTicks - tick;
  return { low: Math.max(low, 0 - tick), high: Math.min(high, lengthTicks - tick) };
}

export function roomToShift(curve: Curve, selection: Selection, lengthTicks: Tick): Room {
  const points = marked(curve, selection);
  return points
    .map((each, place) => (each.chosen ? roomOfOne(points, place, lengthTicks) : null))
    .filter((room): room is Room => room !== null)
    .reduce((all, one) => ({ low: Math.max(all.low, one.low), high: Math.min(all.high, one.high) }), { low: -Infinity, high: Infinity });
}

function valueRoom(curve: Curve, selection: Selection, kind: LaneKind): Room {
  const values = chosenPoints(curve, selection).map((point) => point.value);
  return { low: kind.low - Math.min(...values), high: kind.high - Math.max(...values) };
}

export interface Shift {
  byTicks: number;
  byValue: number;
}

const fixed = (amount: number) => Number(amount.toFixed(6)) || 0;

function griddedInside(wanted: number, room: Room, from: Tick, grid: number, free: boolean): number {
  const held = clamp(wanted, room.low, room.high);
  if (free || held === wanted) return held;
  const onTheGrid = (held === room.high ? Math.floor((from + held) / grid) : Math.ceil((from + held) / grid)) * grid - from;
  return onTheGrid >= room.low && onTheGrid <= room.high ? onTheGrid : held;
}

const NO_SHIFT: Shift = { byTicks: 0, byValue: 0 };

export function groupDragged(curve: Curve, selection: Selection, grabbed: PointId, wanted: LinePoint, view: DragView): Shift {
  const { axis, kind, height, grid, free, lengthTicks } = view;
  const point = pointNamed(curve, grabbed);
  if (!point) return NO_SHIFT;
  const tick = laneTick(wanted.x, axis, grid, free, lengthTicks);
  const byTicks = griddedInside(tick - point.tick, roomToShift(curve, selection, lengthTicks), point.tick, grid, free);
  const values = valueRoom(curve, selection, kind);
  return { byTicks, byValue: fixed(clamp(valueAtY(wanted.y, kind, height) - point.value, values.low, values.high)) };
}

const ARRIVING = { fromTheLeft: 0, staying: 1, fromTheRight: 2 } as const;

const arrival = (moves: boolean, byTicks: number) =>
  !moves || byTicks === 0 ? ARRIVING.staying : byTicks > 0 ? ARRIVING.fromTheLeft : ARRIVING.fromTheRight;

export function shifted(curve: Curve, selection: Selection, { byTicks, byValue }: Shift): { curve: CurvePoint[]; moved: Selection } {
  const order = marked(curve, selection)
    .map(({ point, chosen }) => ({
      point: { tick: point.tick + (chosen ? byTicks : 0), value: chosen ? fixed(point.value + byValue) : point.value, ...keptBend(point) },
      chosen,
      rank: arrival(chosen, byTicks),
    }))
    .sort((a, b) => a.point.tick - b.point.tick || a.rank - b.rank);
  const points = order.map(({ point }) => point);
  const moved = lanePoints(points)
    .filter((_, place) => order[place].chosen)
    .map(idOf);
  return { curve: points, moved };
}

export function followedTo(curve: Curve, selection: Selection, point: PointId, by: Shift): PointId | undefined {
  const place = chosenPoints(curve, selection).findIndex((each) => same(each, point));
  return place === -1 ? undefined : shifted(curve, selection, by).moved[place];
}

export function groupMoved(selection: Selection, { byTicks, byValue }: Shift): CurveEdit | null {
  if (selection.length === 0 || (byTicks === 0 && byValue === 0)) return null;
  return { type: "moveSeveral", points: selection.map(idOf), byTicks, byValue };
}

export const groupDeleted = (selection: Selection): CurveEdit => ({ type: "deleteSeveral", points: selection.map(idOf) });

export function groupKeyed(curve: Curve, selection: Selection, { key, shift }: PointKey, { grid, kind, lengthTicks }: NudgeRoom): CurveEdit | null {
  if (DELETING_KEYS.has(key)) return groupDeleted(selection);
  const sideways = GRID_STEPS_SIDEWAYS.get(key);
  if (sideways !== undefined) {
    const room = roomToShift(curve, selection, lengthTicks);
    return groupMoved(selection, { byTicks: clamp(sideways * grid, room.low, room.high), byValue: 0 });
  }
  const upwards = STEPS_UPWARDS.get(key);
  if (upwards === undefined) return null;
  const room = valueRoom(curve, selection, kind);
  return groupMoved(selection, { byTicks: 0, byValue: fixed(clamp(upwards * (shift ? STEPS_WITH_SHIFT : 1) * kind.step, room.low, room.high)) });
}

export function selectionAfter(curve: Curve, edit: CurveEdit): Selection {
  if (edit.type === "moveSeveral") return shifted(curve, edit.points, edit).moved;
  if (edit.type === "write") return lanePoints(edit.points).map(idOf);
  return NOTHING_CHOSEN;
}

export interface Copied {
  setting: LaneSetting;
  points: CurvePoint[];
}

export function copiedFrom(curve: Curve, selection: Selection, setting: LaneSetting): Copied | null {
  const points = chosenPoints(curve, selection);
  if (points.length === 0) return null;
  const start = points[0].tick;
  const last = points.length - 1;
  const rampOutKept = (point: CurvePoint, place: number) => (place < last ? keptBend(point) : {});
  return { setting, points: points.map((point, place) => ({ tick: point.tick - start, value: point.value, ...rampOutKept(point, place) })) };
}

const carried = (value: number, from: LaneKind, to: LaneKind) => valueFixed(to.low + ((value - from.low) / (from.high - from.low)) * (to.high - to.low), to);

export function pasted(copied: Copied, setting: LaneSetting, at: Tick, lengthTicks: Tick): CurveEdit | null {
  const from = LANES[copied.setting];
  const to = LANES[setting];
  const points = copied.points
    .map((point) => ({ tick: at + point.tick, value: carried(point.value, from, to), ...keptBend(point) }))
    .filter(({ tick }) => tick <= lengthTicks);
  return points.length === 0 ? null : { type: "write", points };
}
