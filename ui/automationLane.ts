import { curveValueAt, type Curve } from "./automation";
import type { Automated, CurvePoint, CurveEdit, ProjectView, Tick, TrackId } from "./bridge";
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

export function curveLine(curve: Curve, axis: TimeAxis, kind: LaneKind, height: number): LinePoint[] {
  if (curve.length === 0) return [];
  const at = (point: CurvePoint): LinePoint => ({ x: tickToX(point.tick, axis), y: yOfValue(point.value, kind, height) });
  const inner = curve.map(at);
  return [{ x: 0, y: inner[0].y }, ...inner, { x: axis.width, y: inner[inner.length - 1].y }];
}

export function laneTick(x: number, axis: TimeAxis, grid: number, free: boolean, lengthTicks: Tick): Tick {
  const tick = xToTick(x, axis);
  return clamp(free ? Math.round(tick) : snapNearest(tick, grid), 0, lengthTicks);
}

const holdsAPoint = (curve: Curve, tick: Tick) => curve.some((point) => point.tick === tick);

export function pointAdded(curve: Curve, tick: Tick, value: number): CurveEdit | null {
  return holdsAPoint(curve, tick) ? null : { type: "add", tick, value };
}

export function pointAtPlayhead({ curve, own }: Lane, playheadTick: Tick, lengthTicks: Tick): CurveEdit | null {
  const tick = Math.round(clamp(playheadTick, 0, lengthTicks));
  return pointAdded(curve, tick, curveValueAt(curve, tick) ?? own);
}

export function pointMoved(curve: Curve, fromTick: Tick, tick: Tick, value: number): CurveEdit | null {
  const from = curve.find((point) => point.tick === fromTick);
  if (!from || (tick === fromTick && value === from.value)) return null;
  if (tick !== fromTick && holdsAPoint(curve, tick)) return null;
  return { type: "move", fromTick, tick, value };
}

export interface PointKey {
  key: string;
  shift: boolean;
}

export interface NudgeRoom {
  grid: number;
  kind: LaneKind;
  lengthTicks: Tick;
}

const STEPS_WITH_SHIFT = 10;

export function pointNudged(curve: Curve, point: CurvePoint, { key, shift }: PointKey, { grid, kind, lengthTicks }: NudgeRoom): CurveEdit | null {
  if (key === "Delete" || key === "Backspace") return { type: "delete", tick: point.tick };
  const steps = shift ? STEPS_WITH_SHIFT : 1;
  const sideways = { ArrowLeft: -grid, ArrowRight: grid }[key];
  if (sideways !== undefined) {
    const tick = point.tick + sideways;
    return tick < 0 || tick > lengthTicks ? null : pointMoved(curve, point.tick, tick, point.value);
  }
  const upwards = { ArrowUp: 1, ArrowDown: -1 }[key];
  if (upwards === undefined) return null;
  return pointMoved(curve, point.tick, point.tick, valueFixed(point.value + upwards * steps * kind.step, kind));
}

export function pointWords(point: CurvePoint, kind: LaneKind, meter: Meter): string {
  return `${kind.name} point at ${positionText(point.tick, meter)}: ${kind.reads(point.value)}`;
}

export function withPointAt(curve: Curve, fromTick: Tick, to: CurvePoint): CurvePoint[] {
  return [...curve.filter((point) => point.tick !== fromTick && point.tick !== to.tick), to].sort((a, b) => a.tick - b.tick);
}

export function lanesToggled(shown: readonly LaneSetting[], setting: LaneSetting): LaneSetting[] {
  return shown.includes(setting) ? shown.filter((each) => each !== setting) : LANE_SETTINGS.filter((each) => each === setting || shown.includes(each));
}
