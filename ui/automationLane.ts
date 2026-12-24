import { MOST_BEND, STRAIGHT, bendOf, curveValueAt, keptBend, rampValue, type Curve } from "./automation";
import type { Automated, BusId, BusView, CurvePoint, CurveEdit, EffectKnobsView, EffectStrip, KnobView, KnobsState, NamedPoint, ProjectView, Tick, TrackId, TrackView } from "./bridge";
import { NO_KNOB, isStepped, knobReads, knobTyped, positionFine, positionOf, positionStep, valueAt } from "./knobScale";
import { sameStrip } from "./strips";
import { panInWords } from "./pan";
import { clamp } from "./pianoRoll/extent";
import { xToTick, tickToX, type TimeAxis } from "./pianoRoll/geometry";
import { positionText, positionTyped, type Meter } from "./pianoRoll/noteText";
import { snapNearest } from "./pianoRoll/snap";

export type FixedLane = Exclude<Automated["setting"], "send" | "control">;

export type SendLane = `send:${BusId}`;

export type KnobLane = `knob:${number}:${number}`;

export type LaneSetting = FixedLane | SendLane | KnobLane;

const TRACK_LANES: readonly FixedLane[] = ["volume", "pan"];

const SEND_LANE_PREFIX = "send:";

export const sendLane = (busId: BusId): SendLane => `${SEND_LANE_PREFIX}${busId}`;

const isSendLane = (setting: LaneSetting): setting is SendLane => setting.startsWith(SEND_LANE_PREFIX);

const KNOB_LANE_PREFIX = "knob:";

export const knobLane = (slot: number, control: number): KnobLane => `${KNOB_LANE_PREFIX}${slot}:${control}`;

const isKnobLane = (setting: LaneSetting): setting is KnobLane => setting.startsWith(KNOB_LANE_PREFIX);

export const busOfLane = (setting: LaneSetting): BusId | null => (isSendLane(setting) ? Number(setting.slice(SEND_LANE_PREFIX.length)) : null);

export interface LaneKind {
  setting: LaneSetting;
  name: string;
  label: string;
  of: string | null;
  inWords: string;
  low: number;
  high: number;
  step: number;
  fine: number;
  rest: number;
  reads(value: number): string;
  typed(text: string): number | null;
  stepped: boolean;
  keptBecause: string | null;
}

const percentOf = (value: number) => `${Math.round(value)}%`;

const PERCENT_TYPED = /^(-?\d+(?:\.\d+)?)\s*%?$/;
const PAN_TYPED = /^(?:([LR])(\d+(?:\.\d+)?)|(C)|(-?\d+(?:\.\d+)?))$/i;

const percentTyped = (text: string): number | null => {
  const parts = PERCENT_TYPED.exec(text.trim());
  return parts ? Number(parts[1]) : null;
};

const fractionTyped = (text: string): number | null => {
  const percent = percentTyped(text);
  return percent === null ? null : percent / 100;
};

const PAN_SIDES: Readonly<Record<string, number>> = { L: -1, R: 1 };

const panTyped = (text: string): number | null => {
  const parts = PAN_TYPED.exec(text.trim());
  if (!parts) return null;
  const [, side, amount, centre, signed] = parts;
  if (side) return PAN_SIDES[side.toUpperCase()] * Number(amount);
  return centre ? 0 : Number(signed);
};

const NOTHING_AFTER_ITS_NAME = null;

export const wholeLabel = ({ label, of }: Pick<LaneKind, "label" | "of">) => (of === NOTHING_AFTER_ITS_NAME ? label : `${label} \u00b7 ${of}`);

export const LANES: Readonly<Record<FixedLane, LaneKind>> = {
  volume: { setting: "volume", name: "Volume", label: "Volume", of: NOTHING_AFTER_ITS_NAME, inWords: "volume", low: 0, high: 1, step: 0.01, fine: 0.01, rest: 1, reads: (value) => percentOf(value * 100), typed: fractionTyped, stepped: false, keptBecause: null },
  pan: { setting: "pan", name: "Pan", label: "Pan", of: NOTHING_AFTER_ITS_NAME, inWords: "pan", low: -100, high: 100, step: 1, fine: 1, rest: 0, reads: (value) => panInWords(Math.round(value)), typed: panTyped, stepped: false, keptBecause: null },
  masterVolume: { setting: "masterVolume", name: "Master volume", label: "Master volume", of: NOTHING_AFTER_ITS_NAME, inWords: "master volume", low: 0, high: 100, step: 1, fine: 1, rest: 100, reads: percentOf, typed: percentTyped, stepped: false, keptBecause: null },
};

const SEND_WORD = "Send";

function sendKind(setting: SendLane, busName: string | undefined): LaneKind {
  const name = busName === undefined ? SEND_WORD : `${SEND_WORD} to ${busName}`;
  return { setting, name, label: name, of: NOTHING_AFTER_ITS_NAME, inWords: `${name.charAt(0).toLowerCase()}${name.slice(1)}`, low: 0, high: 100, step: 1, fine: 1, rest: 0, reads: percentOf, typed: percentTyped, stepped: false, keptBecause: null };
}

export type LaneSurroundings = Pick<ProjectView, "buses" | "effectKnobs">;

const NOTHING_AROUND: LaneSurroundings = { buses: [], effectKnobs: [] };

interface KnobFound {
  effect: EffectKnobsView;
  knob: KnobView;
}

const partsOfLane = (setting: KnobLane): number[] => setting.slice(KNOB_LANE_PREFIX.length).split(":").map(Number);

function knobOfLane(setting: KnobLane, effectKnobs: readonly EffectKnobsView[]): KnobFound | null {
  const [slot, control] = partsOfLane(setting);
  const effect = effectKnobs.find((each) => each.slot === slot);
  const knob = effect?.knobs.find((each) => each.id === control);
  return effect && knob ? { effect, knob } : null;
}

const KNOB_WORD = "Knob";
const MASTER_WORD = "Master";

function stripPrefix(of: EffectStrip, buses: readonly BusView[]): string {
  if (of.strip === "master") return `${MASTER_WORD}: `;
  if (of.strip === "track") return "";
  const bus = buses.find((each) => each.id === of.bus);
  return bus ? `${bus.name}: ` : "";
}

const effectName = (effect: EffectKnobsView, buses: readonly BusView[]) => `${stripPrefix(effect.of, buses)}${effect.effect}`;

const knobName = (knob: KnobView) => (knob.name === "" ? `${KNOB_WORD} ${knob.id}` : knob.name);

const knobLaneName = ({ effect, knob }: KnobFound, buses: readonly BusView[]) => `${effectName(effect, buses)} \u203a ${knobName(knob)}`;

const KEPT_WITH_ITS_PLUGIN: Readonly<Record<Exclude<KnobsState, "read">, string>> = {
  missing: "is missing: its curves are kept",
  notRunning: "isn't running: its curves are kept",
};
const KEPT_AND_NOT_OFFERED = "The plugin no longer offers this knob: its curve is kept and not played";

function whyKept({ effect, knob }: KnobFound): string | null {
  if (effect.state !== "read") return `${effect.effect} ${KEPT_WITH_ITS_PLUGIN[effect.state]}`;
  return knob.offered ? null : KEPT_AND_NOT_OFFERED;
}

function knobKind(setting: KnobLane, found: KnobFound | null, buses: readonly BusView[]): LaneKind {
  const name = found ? knobLaneName(found, buses) : KNOB_WORD;
  const knob = found?.knob ?? NO_KNOB;
  return {
    setting,
    name,
    label: found ? knobName(found.knob) : KNOB_WORD,
    of: found ? effectName(found.effect, buses) : NOTHING_AFTER_ITS_NAME,
    inWords: name,
    low: 0,
    high: 1,
    step: positionStep(knob),
    fine: positionFine(knob),
    rest: clamp(positionOf(knob, knob.value), 0, 1),
    reads: (position) => knobReads(knob, valueAt(knob, position)),
    typed: (text) => knobTyped(knob, text),
    stepped: isStepped(knob),
    keptBecause: found ? whyKept(found) : null,
  };
}

export function kindOf(setting: LaneSetting, around: LaneSurroundings = NOTHING_AROUND): LaneKind {
  if (isKnobLane(setting)) return knobKind(setting, knobOfLane(setting, around.effectKnobs), around.buses);
  if (!isSendLane(setting)) return LANES[setting];
  const busId = busOfLane(setting);
  return sendKind(setting, around.buses.find((bus) => bus.id === busId)?.name);
}

export interface Lane {
  curve: Curve;
  own: number;
}

export type LaneProject = Pick<ProjectView, "tracks" | "buses" | "masterVolume" | "masterVolumeCurve" | "effectKnobs">;

const knobLanesOn = (effectKnobs: readonly EffectKnobsView[], strip: EffectStrip): KnobLane[] =>
  effectKnobs.filter((effect) => sameStrip(effect.of, strip)).flatMap((effect) => effect.knobs.map((knob) => knobLane(effect.slot, knob.id)));

const busesFedBy = (track: Pick<TrackView, "outputBus" | "sends">): BusId[] => [
  ...new Set([...(track.outputBus === null ? [] : [track.outputBus]), ...track.sends.map((send) => send.busId)]),
];

export function lanesFor(project: Pick<ProjectView, "tracks" | "effectKnobs">, trackId: TrackId | null): readonly LaneSetting[] {
  const masterKnobs = knobLanesOn(project.effectKnobs, { strip: "master" });
  const track = project.tracks.find((each) => each.id === trackId);
  if (!track) return ["masterVolume", ...masterKnobs];
  return [
    ...TRACK_LANES,
    ...track.sends.map((send) => sendLane(send.busId)),
    ...knobLanesOn(project.effectKnobs, { strip: "track", track: track.id }),
    ...busesFedBy(track).flatMap((bus) => knobLanesOn(project.effectKnobs, { strip: "bus", bus })),
    "masterVolume",
    ...masterKnobs,
  ];
}

export const MOST_KNOB_SWITCHES = 8;

export interface LaneToAdd {
  setting: KnobLane;
  name: string;
}

export interface MoreLanes {
  type: "more";
  slot: number;
  effect: string;
  lanes: readonly LaneToAdd[];
}

export type LaneRowItem = { type: "switch"; setting: LaneSetting } | MoreLanes;

const slotOfLane = (setting: LaneSetting | undefined): number | null => (setting !== undefined && isKnobLane(setting) ? partsOfLane(setting)[0] : null);

function knobsOfEffectsWithMany(effectKnobs: readonly EffectKnobsView[]): ReadonlyMap<LaneSetting, KnobFound> {
  const withMany = effectKnobs.filter((effect) => effect.knobs.length > MOST_KNOB_SWITCHES);
  return new Map(withMany.flatMap((effect) => effect.knobs.map((knob): [LaneSetting, KnobFound] => [knobLane(effect.slot, knob.id), { effect, knob }])));
}

export function laneRow(project: Pick<ProjectView, "tracks" | "effectKnobs" | "buses">, trackId: TrackId | null, shown: readonly LaneSetting[]): LaneRowItem[] {
  const settings = lanesFor(project, trackId);
  const ofMany = knobsOfEffectsWithMany(project.effectKnobs);
  const showing = new Set(shown);
  const inTheRow = (effect: EffectKnobsView, knob: KnobView) => knob.curve.length > 0 || showing.has(knobLane(effect.slot, knob.id));
  const moreOf = (effect: EffectKnobsView): LaneRowItem[] => {
    const lanes = effect.knobs.filter((knob) => !inTheRow(effect, knob)).map((knob) => ({ setting: knobLane(effect.slot, knob.id), name: knobName(knob) }));
    return lanes.length === 0 ? [] : [{ type: "more", slot: effect.slot, effect: effectName(effect, project.buses), lanes }];
  };
  return settings.flatMap((setting, place): LaneRowItem[] => {
    const found = ofMany.get(setting);
    if (!found) return [{ type: "switch", setting }];
    const itsSwitch: LaneRowItem[] = inTheRow(found.effect, found.knob) ? [{ type: "switch", setting }] : [];
    const lastOfItsEffect = slotOfLane(settings[place + 1]) !== found.effect.slot;
    return lastOfItsEffect ? [...itsSwitch, ...moreOf(found.effect)] : itsSwitch;
  });
}

export function automatedOf(setting: LaneSetting, trackId: TrackId | null, { effectKnobs }: Pick<ProjectView, "effectKnobs">): Automated | null {
  if (setting === "masterVolume") return { setting };
  if (isKnobLane(setting)) {
    const found = knobOfLane(setting, effectKnobs);
    return found ? { setting: "control", of: found.effect.of, slot: found.effect.slot, control: found.knob.id } : null;
  }
  if (trackId === null) return null;
  if (!isSendLane(setting)) return { setting, trackId };
  return { setting: "send", trackId, busId: Number(setting.slice(SEND_LANE_PREFIX.length)) };
}

const laneAtRest = (own: number): Lane => ({ curve: [], own });

function laneFromKnob(setting: KnobLane, effectKnobs: readonly EffectKnobsView[]): Lane {
  const found = knobOfLane(setting, effectKnobs);
  return found ? { curve: found.knob.curve, own: clamp(positionOf(found.knob, found.knob.value), 0, 1) } : laneAtRest(0);
}

function laneFromSend(track: TrackView, busId: BusId): Lane | null {
  const send = track.sends.find((each) => each.busId === busId);
  return send ? { curve: send.curve, own: send.amount } : null;
}

function laneOnTrack(track: TrackView, setting: Exclude<FixedLane, "masterVolume"> | SendLane): Lane | null {
  const busId = busOfLane(setting);
  if (busId !== null) return laneFromSend(track, busId);
  if (setting === "volume") return { curve: track.volumeCurve, own: track.volume };
  return { curve: track.panCurve, own: track.pan };
}

export function laneOf(project: LaneProject, trackId: TrackId | null, setting: LaneSetting): Lane {
  if (setting === "masterVolume") return { curve: project.masterVolumeCurve, own: project.masterVolume };
  if (isKnobLane(setting)) return laneFromKnob(setting, project.effectKnobs);
  const track = project.tracks.find((each) => each.id === trackId);
  const onTrack = track ? laneOnTrack(track, setting) : null;
  return onTrack ?? laneAtRest(kindOf(setting).rest);
}

const onStep = (value: number, kind: LaneKind) => clamp(Math.round(value / kind.fine) * kind.fine, kind.low, kind.high);

export const valueFixed = (value: number, kind: LaneKind) => Number(onStep(value, kind).toFixed(6));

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

export interface LaneMark {
  y: number;
  words: string | null;
  wraps: boolean;
}

const MARK_LABEL_GAP_PX = 12;
const TWO_LINE_LABEL_GAP_PX = 20;
const MARK_LINE_GAP_PX = 4;

const stepsOf = (kind: LaneKind) => Math.max(1, Math.round((kind.high - kind.low) / kind.step));

const hasRoomForALineAStep = (kind: LaneKind, height: number) => height / stepsOf(kind) >= MARK_LINE_GAP_PX;

function markedValues(kind: LaneKind, height: number): number[] {
  if (!kind.stepped || !hasRoomForALineAStep(kind, height)) return [kind.low, kind.high];
  const steps = stepsOf(kind);
  return Array.from({ length: steps + 1 }, (_, step) => kind.low + ((kind.high - kind.low) * step) / steps);
}

const hasRoom = (mark: LaneMark, lastLabelled: LaneMark, top: LaneMark) =>
  lastLabelled.y - mark.y >= MARK_LABEL_GAP_PX && mark.y - top.y >= MARK_LABEL_GAP_PX;

function labelledWhereThereIsRoom(marks: readonly LaneMark[]): LaneMark[] {
  const [bottom, ...above] = marks;
  const top = marks[marks.length - 1];
  return above.reduce(
    ({ shown, lastLabelled }, mark) =>
      mark === top || hasRoom(mark, lastLabelled, top) ? { shown: [...shown, mark], lastLabelled: mark } : { shown: [...shown, { ...mark, words: null }], lastLabelled },
    { shown: [bottom], lastLabelled: bottom },
  ).shown;
}

function wrappingWhereThereIsRoom(marks: readonly LaneMark[]): LaneMark[] {
  const labelled = marks.filter((mark) => mark.words !== null);
  const nearestLabel = (mark: LaneMark) => Math.min(...labelled.filter((other) => other !== mark).map((other) => Math.abs(other.y - mark.y)));
  return marks.map((mark) => ({ ...mark, wraps: mark.words !== null && nearestLabel(mark) >= TWO_LINE_LABEL_GAP_PX }));
}

export function laneMarks(kind: LaneKind, height: number): LaneMark[] {
  if (kind.keptBecause !== null) return [];
  const marks = markedValues(kind, height).map((value) => ({ y: yOfValue(value, kind, height), words: kind.reads(value), wraps: false }));
  return wrappingWhereThereIsRoom(labelledWhereThereIsRoom(marks));
}

export const nowLineY = (kind: LaneKind, own: number, height: number): number => Math.min(height, Math.max(0, yOfValue(own, kind, height)));

export const emptyLaneHint = (kind: LaneKind, own: number) => `Now ${kind.reads(own)}. Click to add a point.`;

const HINT_CLEAR_OF_ITS_LINE_PX = 2;

export const hintTop = (lineY: number, hintHeight: number): number =>
  lineY >= hintHeight + HINT_CLEAR_OF_ITS_LINE_PX ? lineY - hintHeight - HINT_CLEAR_OF_ITS_LINE_PX : lineY + HINT_CLEAR_OF_ITS_LINE_PX;

export const readoutWords = (point: CurvePoint, kind: LaneKind, meter: Meter) => `${kind.reads(point.value)} at ${positionText(point.tick, meter)}`;

type ReadoutSide = "left" | "right";

export const readoutSide = (x: number, width: number): ReadoutSide => (x > width / 2 ? "left" : "right");

export function nearestPoint<P extends CurvePoint>(points: readonly P[], spot: LinePoint, axis: TimeAxis, kind: LaneKind, height: number, reach: number): P | null {
  const away = (point: P) => apart(dotAt(point, axis, kind, height), spot);
  return points.reduce<P | null>((nearest, point) => (away(point) <= reach && (nearest === null || away(point) < away(nearest)) ? point : nearest), null);
}

const HELD_BY_ITS_MIDDLE: LinePoint = { x: 0, y: 0 };

export const grabOffset = (dot: LinePoint, pressed: LinePoint, reach: number): LinePoint =>
  apart(dot, pressed) <= reach ? { x: pressed.x - dot.x, y: pressed.y - dot.y } : HELD_BY_ITS_MIDDLE;

export const lessOffset = (spot: LinePoint, offset: LinePoint): LinePoint => ({ x: spot.x - offset.x, y: spot.y - offset.y });

export const withinThePlot = (y: number, height: number, reach: number) => y >= -reach && y <= height + reach;

const BENT_RAMP_STEPS = 32;

const isRamp = (from: CurvePoint, to: CurvePoint | undefined): to is CurvePoint => to !== undefined && to.tick > from.tick;

function alongTheBend(from: CurvePoint, to: CurvePoint | undefined, axis: TimeAxis, kind: LaneKind, height: number): LinePoint[] {
  if (bendOf(from) === STRAIGHT || !isRamp(from, to)) return [];
  return Array.from({ length: BENT_RAMP_STEPS - 1 }, (_, step) => {
    const tick = from.tick + ((to.tick - from.tick) * (step + 1)) / BENT_RAMP_STEPS;
    return { x: tickToX(tick, axis), y: yOfValue(rampValue(from, to, tick), kind, height) };
  });
}

export function curveLine(curve: Curve, axis: TimeAxis, kind: LaneKind, height: number): LinePoint[] {
  if (curve.length === 0) return [];
  const inner = curve.flatMap((point, place) => [dotAt(point, axis, kind, height), ...alongTheBend(point, curve[place + 1], axis, kind, height)]);
  return [{ x: 0, y: inner[0].y }, ...inner, { x: axis.width, y: inner[inner.length - 1].y }];
}

function steppedLine(curve: Curve, axis: TimeAxis, kind: LaneKind, height: number): LinePoint[] {
  if (curve.length === 0) return [];
  const yAt = (x: number) => yOfValue(valueFixed(curveValueAt(curve, xToTick(x, axis)) ?? kind.rest, kind), kind, height);
  const line: LinePoint[] = [{ x: 0, y: yAt(0) }];
  for (let x = 1; x <= axis.width; x += 1) {
    const y = yAt(x);
    const before = line[line.length - 1].y;
    if (y !== before) line.push({ x, y: before }, { x, y });
  }
  return [...line, { x: axis.width, y: line[line.length - 1].y }];
}

export const laneLine = (curve: Curve, axis: TimeAxis, kind: LaneKind, height: number): LinePoint[] =>
  kind.stepped ? steppedLine(curve, axis, kind, height) : curveLine(curve, axis, kind, height);

export const RAMP_REACH_PX = 6;

export function rampAt(curve: Curve, at: LinePoint, axis: TimeAxis, kind: LaneKind, height: number): PointId | null {
  const tick = xToTick(at.x, axis);
  const place = curve.findIndex((from, place) => isRamp(from, curve[place + 1]) && from.tick < tick && tick < curve[place + 1].tick);
  if (place === -1) return null;
  const y = yOfValue(rampValue(curve[place], curve[place + 1], tick), kind, height);
  if (Math.abs(y - at.y) > RAMP_REACH_PX) return null;
  const { tick: from, which } = lanePoints(curve)[place];
  return { tick: from, which };
}

const BENDS_ACROSS_THE_LANE = 2;
const BEND_STEP = 0.01;

export function bendDragged(from: number, pressedY: number, pointerY: number, height: number): number {
  const bend = clamp(from + ((pressedY - pointerY) / height) * BENDS_ACROSS_THE_LANE, -MOST_BEND, MOST_BEND);
  return Number((Math.round(bend / BEND_STEP) * BEND_STEP).toFixed(2));
}

export function rampBent(curve: Curve, ramp: PointId, bend: number): CurveEdit | null {
  const place = placeOf(curve, ramp);
  return place === -1 || bendOf(curve[place]) === bend ? null : { type: "bend", tick: ramp.tick, which: ramp.which, bend };
}

export const rampStraightened = (curve: Curve, ramp: PointId): CurveEdit | null => rampBent(curve, ramp, STRAIGHT);

export function bentPreview(curve: Curve, ramp: PointId, bend: number): CurvePoint[] {
  const place = placeOf(curve, ramp);
  return curve.map((point, each) => (each === place ? { ...point, bend } : point));
}

export function rampBend(curve: Curve, ramp: PointId): number {
  const place = placeOf(curve, ramp);
  return place === -1 ? STRAIGHT : bendOf(curve[place]);
}

export function laneTick(x: number, axis: TimeAxis, grid: number, free: boolean, lengthTicks: Tick): Tick {
  const tick = xToTick(x, axis);
  return clamp(free ? Math.round(tick) : snapNearest(tick, grid), 0, lengthTicks);
}

export type JumpSide = "before" | "after";

export type PointId = NamedPoint;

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

const refused = (words: string): Refused => ({ type: "refused", words });

const refusedAtOnce = (tick: Tick, meter: Meter): Refused =>
  refused(`${positionText(tick, meter)} already holds two points, the most one moment can hold.`);

export function pointAdded(curve: Curve, tick: Tick, value: number, meter: Meter): LaneEdit {
  return holdsTwo(curve, tick) ? refusedAtOnce(tick, meter) : { type: "add", tick, value };
}

export function addedAs(curve: Curve, tick: Tick): PointId {
  return { tick, which: pointsAt(curve, tick) === 0 ? "first" : "second" };
}

const arrivesSecond = (othersThere: boolean, from: PointId, tick: Tick) =>
  othersThere && (from.tick > tick || (from.tick === tick && from.which === "second"));

const othersAt = (curve: Curve, tick: Tick, from: PointId) => pointsAt(curve, tick) - (tick === from.tick ? 1 : 0);

export function movedAs(curve: Curve, from: PointId, tick: Tick): PointId {
  return { tick, which: arrivesSecond(othersAt(curve, tick, from) > 0, from, tick) ? "second" : "first" };
}

export const playheadPointTick = (playheadTick: Tick, lengthTicks: Tick): Tick => Math.round(clamp(playheadTick, 0, lengthTicks));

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

export const written = (points: readonly CurvePoint[]): CurveEdit | null => (points.length === 0 ? null : { type: "write", points: [...points] });

export const pointDeleted = ({ tick, which }: PointId): CurveEdit => ({ type: "delete", tick, which });

export interface TypedPoint {
  value: string;
  position: string;
}

export type SetRoom = Pick<NudgeRoom, "kind" | "lengthTicks" | "meter">;

const rangeWords = (kind: LaneKind) => `${kind.name} takes ${kind.reads(kind.low)} to ${kind.reads(kind.high)}.`;

function valueTyped(text: string, kind: LaneKind): number | Refused {
  const value = kind.typed(text);
  if (value === null) return refused(`\u201c${text.trim()}\u201d isn't a ${kind.inWords} value. ${rangeWords(kind)}`);
  return value < kind.low || value > kind.high ? refused(rangeWords(kind)) : valueFixed(value, kind);
}

export const pointNamed = (curve: Curve, { tick, which }: PointId): LanePoint | undefined =>
  lanePoints(curve).find((point) => point.tick === tick && point.which === which);

export const typedPointOf = (point: CurvePoint, kind: LaneKind, meter: Meter): TypedPoint => ({
  value: kind.reads(point.value),
  position: positionText(point.tick, meter),
});

export function pointSet(curve: Curve, point: PointId, typed: TypedPoint, { kind, lengthTicks, meter }: SetRoom): LaneEdit | null {
  const value = valueTyped(typed.value, kind);
  if (typeof value !== "number") return value;
  const position = positionTyped(typed.position, meter, lengthTicks);
  if ("refused" in position) return refused(position.refused);
  return pointMoved(curve, point, position.tick, value, meter);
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

export const STEPS_WITH_SHIFT = 10;

type NudgedPoint = CurvePoint & PointId;

export const DELETING_KEYS: ReadonlySet<string> = new Set(["Delete", "Backspace"]);
export const GRID_STEPS_SIDEWAYS: ReadonlyMap<string, number> = new Map([["ArrowLeft", -1], ["ArrowRight", 1]]);
export const STEPS_UPWARDS: ReadonlyMap<string, number> = new Map([["ArrowUp", 1], ["ArrowDown", -1]]);

function nudgedSideways(curve: Curve, point: NudgedPoint, gridSteps: number, { grid, lengthTicks, meter }: NudgeRoom): LaneEdit | null {
  const tick = point.tick + gridSteps * grid;
  return tick < 0 || tick > lengthTicks ? null : pointMoved(curve, point, tick, point.value, meter);
}

function nudgedUpwards(curve: Curve, point: NudgedPoint, steps: number, { kind, meter }: NudgeRoom): LaneEdit | null {
  return pointMoved(curve, point, point.tick, valueFixed(point.value + steps * kind.step, kind), meter);
}

export function pointNudged(curve: Curve, point: NudgedPoint, { key, shift }: PointKey, room: NudgeRoom): LaneEdit | null {
  if (DELETING_KEYS.has(key)) return pointDeleted(point);
  const sideways = GRID_STEPS_SIDEWAYS.get(key);
  if (sideways !== undefined) return nudgedSideways(curve, point, sideways, room);
  const upwards = STEPS_UPWARDS.get(key);
  if (upwards === undefined) return null;
  return nudgedUpwards(curve, point, upwards * (shift ? STEPS_WITH_SHIFT : 1), room);
}

const JUMP_WORDS: Readonly<Record<JumpSide, string>> = { before: ", before the jump", after: ", after the jump" };

export function pointWords(point: CurvePoint & { jump?: JumpSide | null }, kind: LaneKind, meter: Meter): string {
  const jump = point.jump ? JUMP_WORDS[point.jump] : "";
  return `${kind.name} point at ${positionText(point.tick, meter)}${jump}: ${kind.reads(point.value)}`;
}

const bendWords = (bend: number) => (bend === STRAIGHT ? "straight" : `bent ${bend > STRAIGHT ? "up" : "down"} ${Math.round(Math.abs(bend) * 100)}%`);

export const rampWords = (from: LanePoint, bend: number, kind: LaneKind, meter: Meter): string => `Ramp from ${pointWords(from, kind, meter)}, ${bendWords(bend)}`;

export const settingPointWords = (point: LanePoint, kind: LaneKind, meter: Meter): string =>
  `Set the ${kind.inWords} ${pointWords(point, kind, meter).slice(kind.name.length + 1)}`;

export interface DragView {
  axis: TimeAxis;
  kind: LaneKind;
  height: number;
  grid: number;
  free: boolean;
  lengthTicks: Tick;
  dotSize: number;
}

export interface Dragging {
  to: CurvePoint;
  onto: PointId | null;
}

export interface DragPreview {
  curve: CurvePoint[];
  dragged: LanePoint;
  replaced: LanePoint | null;
}

interface Neighbours {
  before: LanePoint | undefined;
  after: LanePoint | undefined;
}

function neighboursOf(curve: Curve, from: PointId): Neighbours {
  const points = lanePoints(curve);
  const place = placeOf(curve, from);
  return { before: points[place - 1], after: points[place + 1] };
}

interface HeldRoom {
  low: Tick;
  high: Tick;
  fullBefore: boolean;
  fullAfter: boolean;
}

const tickAwayIfFull = (full: boolean): Tick => (full ? 1 : 0);

function roomBetween({ before, after }: Neighbours, curve: Curve, from: PointId, lengthTicks: Tick): HeldRoom {
  const full = (point: LanePoint | undefined) => point !== undefined && othersAt(curve, point.tick, from) >= MOST_POINTS_AT_ONCE;
  const fullBefore = full(before);
  const fullAfter = full(after);
  return {
    low: before ? before.tick + tickAwayIfFull(fullBefore) : 0,
    high: after ? after.tick - tickAwayIfFull(fullAfter) : lengthTicks,
    fullBefore,
    fullAfter,
  };
}

const griddedIfInside = (gridded: Tick, { low, high }: HeldRoom, held: Tick) => (gridded >= low && gridded <= high ? gridded : held);

function awayFromAFullNeighbour(held: Tick, room: HeldRoom, grid: number): Tick {
  if (held === room.high && room.fullAfter) return griddedIfInside(Math.floor(room.high / grid) * grid, room, held);
  if (held === room.low && room.fullBefore) return griddedIfInside(Math.ceil(room.low / grid) * grid, room, held);
  return held;
}

function heldBetween(neighbours: Neighbours, curve: Curve, from: PointId, tick: Tick, { grid, free, lengthTicks }: DragView): Tick {
  const room = roomBetween(neighbours, curve, from, lengthTicks);
  const held = clamp(tick, room.low, room.high);
  return free || held === tick ? held : awayFromAFullNeighbour(held, room, grid);
}

const overlapping = (a: LinePoint, b: LinePoint, size: number) => Math.abs(a.x - b.x) < size && Math.abs(a.y - b.y) < size;

const apart = (a: LinePoint, b: LinePoint) => Math.hypot(a.x - b.x, a.y - b.y);

export function pointDragged(curve: Curve, from: PointId, wanted: LinePoint, view: DragView): Dragging {
  const { axis, kind, height, grid, free, lengthTicks, dotSize } = view;
  const neighbours = neighboursOf(curve, from);
  const value = valueAtY(wanted.y, kind, height);
  const held = { tick: heldBetween(neighbours, curve, from, laneTick(wanted.x, axis, grid, free, lengthTicks), view), value };
  const dot = dotAt(held, axis, kind, height);
  const [onto] = [neighbours.before, neighbours.after]
    .filter((point): point is LanePoint => point !== undefined)
    .map((point) => ({ point, at: dotAt(point, axis, kind, height) }))
    .filter(({ at }) => overlapping(dot, at, dotSize) || overlapping(wanted, at, dotSize))
    .sort((a, b) => apart(a.at, dot) - apart(b.at, dot));
  if (!onto) return { to: held, onto: null };
  return { to: { tick: onto.point.tick, value }, onto: { tick: onto.point.tick, which: onto.point.which } };
}

export function dragPreview(curve: Curve, from: PointId, { to, onto }: Dragging): DragPreview {
  const draggedPlace = placeOf(curve, from);
  const replacedPlace = onto ? placeOf(curve, onto) : null;
  const others = curve.filter((_, place) => place !== draggedPlace && place !== replacedPlace);
  const second = arrivesSecond(others.some((point) => point.tick === to.tick), from, to.tick);
  const ahead = others.filter((point) => point.tick < to.tick || (point.tick === to.tick && second));
  const shown = [...ahead, { ...to, ...keptBend(curve[draggedPlace]) }, ...others.slice(ahead.length)];
  return { curve: shown, dragged: lanePoints(shown)[ahead.length], replaced: replacedPlace === null ? null : lanePoints(curve)[replacedPlace] };
}

export function dragDropped(curve: Curve, from: PointId, { to, onto }: Dragging, meter: Meter): LaneEdit | null {
  if (!onto) return pointMoved(curve, from, to.tick, to.value, meter);
  return { type: "moveOnto", fromTick: from.tick, fromWhich: from.which, ontoTick: onto.tick, ontoWhich: onto.which, value: to.value };
}

export function lanesToggled(shown: readonly LaneSetting[], setting: LaneSetting, offered: readonly LaneSetting[]): LaneSetting[] {
  if (shown.includes(setting)) return shown.filter((each) => each !== setting);
  const elsewhere = shown.filter((each) => !offered.includes(each));
  return [...offered.filter((each) => each === setting || shown.includes(each)), ...elsewhere];
}
