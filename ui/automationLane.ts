import { curveValueAt, type Curve } from "./automation";
import type { Automated, CurvePoint, CurveEdit, ProjectView, Tick, TrackId, Which } from "./bridge";
import { panInWords } from "./pan";
import { clamp } from "./pianoRoll/extent";
import { xToTick, tickToX, type TimeAxis } from "./pianoRoll/geometry";
import { positionText, type Meter } from "./pianoRoll/noteText";
import { snapNearest } from "./pianoRoll/snap";

export type LaneSetting = Automated["setting"];

export const LANE_SETTINGS: readonly LaneSetting[] = ["volume", "pan", "reverbSend", "masterVolume"];

export interface LaneKind {
  setting: LaneSetting;
  name: string;
  low: number;
  high: number;
  step: number;
  rest: number;
  reads(value: number): string;
}

const percentOf = (value: number) => `${Math.round(value)}%`;

export const LANES: Readonly<Record<LaneSetting, LaneKind>> = {
  volume: { setting: "volume", name: "Volume", low: 0, high: 1, step: 0.01, rest: 1, reads: (value) => percentOf(value * 100) },
  pan: { setting: "pan", name: "Pan", low: -100, high: 100, step: 1, rest: 0, reads: (value) => panInWords(Math.round(value)) },
  reverbSend: { setting: "reverbSend", name: "Reverb send", low: 0, high: 100, step: 1, rest: 0, reads: percentOf },
  masterVolume: { setting: "masterVolume", name: "Master volume", low: 0, high: 100, step: 1, rest: 100, reads: percentOf },
};

export interface Lane {
  curve: Curve;
  own: number;
}

export function lanesFor(trackId: TrackId | null): readonly LaneSetting[] {
  return trackId === null ? LANE_SETTINGS.filter((setting) => setting === "masterVolume") : LANE_SETTINGS;
}

export function automatedOf(setting: LaneSetting, trackId: TrackId | null): Automated | null {
  if (setting === "masterVolume") return { setting };
  return trackId === null ? null : { setting, trackId };
}

export type LaneProject = Pick<ProjectView, "tracks" | "masterVolume" | "masterVolumeCurve">;

export function laneOf(project: LaneProject, trackId: TrackId | null, setting: LaneSetting): Lane {
  if (setting === "masterVolume") return { curve: project.masterVolumeCurve, own: project.masterVolume };
  const track = project.tracks.find((each) => each.id === trackId);
  if (!track) return { curve: [], own: LANES[setting].rest };
  if (setting === "volume") return { curve: track.volumeCurve, own: track.volume };
  if (setting === "pan") return { curve: track.panCurve, own: track.pan };
  return { curve: track.reverbSendCurve, own: track.reverbSend };
}

const onStep = (value: number, kind: LaneKind) => clamp(Math.round(value / kind.step) * kind.step, kind.low, kind.high);

const valueFixed = (value: number, kind: LaneKind) => Number(onStep(value, kind).toFixed(6));

export function yOfValue(value: number, kind: LaneKind, height: number): number {
  return ((kind.high - value) / (kind.high - kind.low)) * height;
}

export function valueAtY(y: number, kind: LaneKind, height: number): number {
  return valueFixed(kind.high - (y / height) * (kind.high - kind.low), kind);
}

export interface LinePoint {
  x: number;
  y: number;
}

export function dotAt(point: CurvePoint, axis: TimeAxis, kind: LaneKind, height: number): LinePoint {
  return { x: tickToX(point.tick, axis), y: yOfValue(point.value, kind, height) };
}

export function curveLine(curve: Curve, axis: TimeAxis, kind: LaneKind, height: number): LinePoint[] {
  if (curve.length === 0) return [];
  const inner = curve.map((point) => dotAt(point, axis, kind, height));
  return [{ x: 0, y: inner[0].y }, ...inner, { x: axis.width, y: inner[inner.length - 1].y }];
}

export function laneTick(x: number, axis: TimeAxis, grid: number, free: boolean, lengthTicks: Tick): Tick {
  const tick = xToTick(x, axis);
  return clamp(free ? Math.round(tick) : snapNearest(tick, grid), 0, lengthTicks);
}

export type JumpSide = "before" | "after";

export interface PointId {
  tick: Tick;
  which: Which;
}

export interface LanePoint extends CurvePoint, PointId {
  jump: JumpSide | null;
}

export const MOST_POINTS_AT_ONCE = 2;

export function lanePoints(curve: Curve): LanePoint[] {
  return curve.map((point, place) => {
    const after = curve[place - 1]?.tick === point.tick;
    const before = curve[place + 1]?.tick === point.tick;
    return { ...point, which: after ? "second" : "first", jump: after ? "after" : before ? "before" : null };
  });
}

const pointsAt = (curve: Curve, tick: Tick) => curve.filter((point) => point.tick === tick).length;

const placeOf = (curve: Curve, { tick, which }: PointId) => {
  const first = curve.findIndex((point) => point.tick === tick);
  const place = which === "first" ? first : first + 1;
  return first === -1 || curve[place]?.tick !== tick ? -1 : place;
};

export const holdsTwo = (curve: Curve, tick: Tick) => pointsAt(curve, tick) >= MOST_POINTS_AT_ONCE;


export interface Refused {
  type: "refused";
  words: string;
}

export type LaneEdit = CurveEdit | Refused;

const refusedAtOnce = (tick: Tick, meter: Meter): Refused => ({
  type: "refused",
  words: `${positionText(tick, meter)} already holds two points, the most one moment can hold.`,
});

export function pointAdded(curve: Curve, tick: Tick, value: number, meter: Meter): LaneEdit {
  return holdsTwo(curve, tick) ? refusedAtOnce(tick, meter) : { type: "add", tick, value };
}

export function addedAs(curve: Curve, tick: Tick): PointId {
  return { tick, which: pointsAt(curve, tick) === 0 ? "first" : "second" };
}

export function movedAs(curve: Curve, from: PointId, tick: Tick): PointId {
  const othersThere = pointsAt(curve, tick) - (tick === from.tick ? 1 : 0);
  if (othersThere === 0 || from.tick < tick) return { tick, which: "first" };
  return { tick, which: from.tick > tick ? "second" : from.which };
}

const playheadPointTick = (playheadTick: Tick, lengthTicks: Tick): Tick => Math.round(clamp(playheadTick, 0, lengthTicks));

export function pointAtPlayhead({ curve, own }: Lane, playheadTick: Tick, lengthTicks: Tick, meter: Meter): LaneEdit {
  const tick = playheadPointTick(playheadTick, lengthTicks);
  return pointAdded(curve, tick, curveValueAt(curve, tick) ?? own, meter);
}

export function pointMoved(curve: Curve, from: PointId, tick: Tick, value: number, meter: Meter): LaneEdit | null {
  const place = placeOf(curve, from);
  if (place === -1 || (tick === from.tick && value === curve[place].value)) return null;
  if (tick !== from.tick && holdsTwo(curve, tick)) return refusedAtOnce(tick, meter);
  return { type: "move", fromTick: from.tick, fromWhich: from.which, tick, value };
}

export interface PointKey {
  key: string;
  shift: boolean;
}

export interface NudgeRoom {
  grid: number;
  kind: LaneKind;
  lengthTicks: Tick;
  meter: Meter;
}

const STEPS_WITH_SHIFT = 10;

export function pointNudged(curve: Curve, point: CurvePoint & PointId, { key, shift }: PointKey, { grid, kind, lengthTicks, meter }: NudgeRoom): LaneEdit | null {
  if (key === "Delete" || key === "Backspace") return { type: "delete", tick: point.tick, which: point.which };
  const steps = shift ? STEPS_WITH_SHIFT : 1;
  const sideways = { ArrowLeft: -grid, ArrowRight: grid }[key];
  if (sideways !== undefined) {
    const tick = point.tick + sideways;
    return tick < 0 || tick > lengthTicks ? null : pointMoved(curve, point, tick, point.value, meter);
  }
  const upwards = { ArrowUp: 1, ArrowDown: -1 }[key];
  if (upwards === undefined) return null;
  return pointMoved(curve, point, point.tick, valueFixed(point.value + upwards * steps * kind.step, kind), meter);
}

const JUMP_WORDS: Readonly<Record<JumpSide, string>> = { before: ", before the jump", after: ", after the jump" };

export function pointWords(point: CurvePoint & { jump?: JumpSide | null }, kind: LaneKind, meter: Meter): string {
  const jump = point.jump ? JUMP_WORDS[point.jump] : "";
  return `${kind.name} point at ${positionText(point.tick, meter)}${jump}: ${kind.reads(point.value)}`;
}

export function withPointAt(curve: Curve, from: PointId, to: CurvePoint): CurvePoint[] {
  const { which } = movedAs(curve, from, to.tick);
  const dragged = placeOf(curve, from);
  const others = curve.filter((_, place) => place !== dragged);
  const ahead = others.filter((point) => point.tick < to.tick || (point.tick === to.tick && which === "second"));
  return [...ahead, to, ...others.slice(ahead.length)];
}

export function lanesToggled(shown: readonly LaneSetting[], setting: LaneSetting): LaneSetting[] {
  return shown.includes(setting) ? shown.filter((each) => each !== setting) : LANE_SETTINGS.filter((each) => each === setting || shown.includes(each));
}
