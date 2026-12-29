import { noteKey, noteKeys, type NoteRef, type NoteView, type VelocityNote } from "../bridge";
import { MAX_VELOCITY, MIN_VELOCITY } from "./editing";
import { tickToX, type Point, type TimeAxis } from "./geometry";

export const BAR_REACH = 6;

export interface Spot {
  tick: number;
  notes: readonly NoteView[];
}

export type Stroke = ReadonlyMap<string, number>;

export const NO_STROKE: Stroke = new Map();

export interface VelocityBar extends NoteRef {
  x: number;
  top: number;
  velocity: number;
  chosen: boolean;
}

const VELOCITY_SPAN = MAX_VELOCITY - MIN_VELOCITY;

const clamp = (value: number, low: number, high: number) => Math.min(high, Math.max(low, value));

export function spotsOf(notes: readonly NoteView[]): Spot[] {
  const byTick = new Map<number, NoteView[]>();
  for (const note of notes) {
    const held = byTick.get(note.startTick);
    if (held) held.push(note);
    else byTick.set(note.startTick, [note]);
  }
  return [...byTick].sort(([a], [b]) => a - b).map(([tick, held]) => ({ tick, notes: held }));
}

export function heldIn(spot: Spot, chosenKeys: ReadonlySet<string>): readonly NoteView[] {
  const chosen = spot.notes.filter((note) => chosenKeys.has(noteKey(note)));
  return chosen.length > 0 ? chosen : spot.notes;
}

export const velocityAtY = (y: number, height: number): number => Math.round(MIN_VELOCITY + clamp(1 - y / height, 0, 1) * VELOCITY_SPAN);

export const barTop = (velocity: number, height: number): number => height * (1 - (clamp(velocity, MIN_VELOCITY, MAX_VELOCITY) - MIN_VELOCITY) / VELOCITY_SPAN);

interface Crossing {
  spot: Spot;
  y: number;
}

function nearestWithinReach(spots: readonly Spot[], x: number, axis: TimeAxis): Spot | null {
  const distance = (spot: Spot) => Math.abs(tickToX(spot.tick, axis) - x);
  const near = spots.filter((spot) => distance(spot) <= BAR_REACH);
  return near.reduce<Spot | null>((best, spot) => (best === null || distance(spot) < distance(best) ? spot : best), null);
}

const withinTheView = ({ x, y }: Point, axis: TimeAxis): Point => ({ x: clamp(x, 0, axis.width), y });

function crossings(spots: readonly Spot[], pressedFrom: Point, pressedTo: Point, axis: TimeAxis): Crossing[] {
  const [from, to] = [withinTheView(pressedFrom, axis), withinTheView(pressedTo, axis)];
  const [low, high] = [Math.min(from.x, to.x), Math.max(from.x, to.x)];
  const yAt = (x: number) => (to.x === from.x ? to.y : from.y + ((to.y - from.y) * (x - from.x)) / (to.x - from.x));
  const between = spots
    .map((spot) => ({ spot, x: tickToX(spot.tick, axis) }))
    .filter(({ x }) => x >= low && x <= high)
    .sort((a, b) => Math.abs(a.x - from.x) - Math.abs(b.x - from.x))
    .map(({ spot, x }) => ({ spot, y: yAt(x) }));
  const near = nearestWithinReach(spots, to.x, axis);
  return near ? [...between, { spot: near, y: to.y }] : between;
}

export function stroked(before: Stroke, spots: readonly Spot[], chosenKeys: ReadonlySet<string>, from: Point, to: Point, axis: TimeAxis, height: number): Stroke {
  const after = new Map(before);
  for (const { spot, y } of crossings(spots, from, to, axis)) {
    for (const note of heldIn(spot, chosenKeys)) after.set(noteKey(note), velocityAtY(y, height));
  }
  return after;
}

const velocityIn = (stroke: Stroke, note: NoteView, key = noteKey(note)) => stroke.get(key) ?? note.velocity;

export function withStroke(notes: NoteView[], stroke: Stroke): NoteView[] {
  if (stroke.size === 0) return notes;
  return notes.map((note) => {
    const velocity = velocityIn(stroke, note);
    return velocity === note.velocity ? note : { ...note, velocity };
  });
}

export function strokeSent(notes: readonly NoteView[], stroke: Stroke): VelocityNote[] | null {
  const changed = notes.flatMap((note) => {
    const velocity = velocityIn(stroke, note);
    return velocity === note.velocity ? [] : [{ clipId: note.clipId, noteId: note.noteId, velocity }];
  });
  return changed.length > 0 ? changed : null;
}

export function velocityBars(notes: readonly NoteView[], selection: readonly NoteRef[], stroke: Stroke, axis: TimeAxis, height: number): VelocityBar[] {
  const chosenKeys = noteKeys(selection);
  return notes
    .map((note) => ({ note, x: tickToX(note.startTick, axis) }))
    .filter(({ x }) => x >= -BAR_REACH && x <= axis.width + BAR_REACH)
    .map(({ note, x }): VelocityBar => {
      const key = noteKey(note);
      const velocity = velocityIn(stroke, note, key);
      return { clipId: note.clipId, noteId: note.noteId, x, velocity, top: barTop(velocity, height), chosen: chosenKeys.has(key) };
    });
}

export interface BarGroup {
  chosen: boolean;
  strength: number;
  stems: string;
  caps: string;
}

export type Strength = (velocity: number) => number;

export const SOLID: Strength = () => 1;

const CAP_WIDTH = 7;
const CAP_HEIGHT = 3;

const stemOf = ({ x, top }: VelocityBar, height: number) => `M${x} ${height}V${top}`;
const capOf = ({ x, top }: VelocityBar) => `M${x - CAP_WIDTH / 2} ${top - CAP_HEIGHT / 2}h${CAP_WIDTH}v${CAP_HEIGHT}h${-CAP_WIDTH}z`;

const groupOf = (bars: readonly VelocityBar[], chosen: boolean, strength: number, height: number): BarGroup => ({
  chosen,
  strength,
  stems: bars.map((bar) => stemOf(bar, height)).join(""),
  caps: bars.map(capOf).join(""),
});

function byStrength(bars: readonly VelocityBar[], strength: Strength): Map<number, VelocityBar[]> {
  const groups = new Map<number, VelocityBar[]>();
  for (const bar of bars) {
    const at = strength(bar.velocity);
    const held = groups.get(at);
    if (held) held.push(bar);
    else groups.set(at, [bar]);
  }
  return new Map([...groups].sort(([a], [b]) => a - b));
}

export const lanePaths = (bars: readonly VelocityBar[], height: number, strength: Strength = SOLID): BarGroup[] =>
  [false, true].flatMap((chosen) => [...byStrength(bars.filter((bar) => bar.chosen === chosen), strength)].map(([at, held]) => groupOf(held, chosen, at, height)));
