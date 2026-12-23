import { noteKey, noteKeys, sameNote, type EditCommand, type NoteRef, type NoteView, type ProjectView } from "../bridge";
import { edgeCrossed, roomToMove, type ClipEdge, type Room, type Timeline } from "./clipRoom";
import { clamp, highest, lowest } from "./extent";
import {
  hitTest,
  inGutter,
  notesInBox,
  padAt,
  pitchAt,
  pitchAtPlace,
  placeOf,
  placesBetween,
  placeSpan,
  pointToCell,
  type Cell,
  type Hit,
  type NoteLike,
  type Point,
  type Rows,
  type Viewport,
} from "./geometry";
import { snapDown, snapNearest, snapUp } from "./snap";

export interface Bounds {
  room: Room;
  rows: Rows;
}

export interface MoveDelta {
  deltaTicks: number;
  deltaPlaces: number;
}

export interface DragDeltas {
  move?: MoveDelta;
  resize?: number;
  draw?: NoteLike | null;
}

interface Reach {
  earliest: number;
  latest: number;
}

const tickReach = (room: Room, grid: number): Reach => ({ earliest: snapUp(room.back, grid), latest: snapDown(room.ahead, grid) });

export function moveDelta(selected: readonly NoteLike[], from: Cell, to: Cell, grid: number, bounds: Bounds): MoveDelta {
  const places = selected.map((n) => placeOf(n.pitch, bounds.rows));
  const { low, high } = placeSpan(bounds.rows);
  const { earliest, latest } = tickReach(bounds.room, grid);
  const deltaTicks = clamp(snapNearest(to.tick - from.tick, grid), earliest, latest);
  const deltaPlaces = clamp(placesBetween(from.row, to.row, bounds.rows), low - lowest(places), high - highest(places));
  return { deltaTicks, deltaPlaces };
}

export interface Drag {
  kind: "move" | "resize" | "box" | "draw";
  origin: Point;
  current: Point;
  notes: NoteView[];
  grabbed?: NoteView;
  additive: boolean;
  clicks: number;
}

type EmptyGridKind = "box" | "draw";

export function isEmptyGridGesture<G extends { kind: string }>(gesture: G): gesture is G & { kind: EmptyGridKind } {
  return gesture.kind === "box" || gesture.kind === "draw";
}

const isDoubleClick = (click: Pick<Drag, "clicks">) => click.clicks > 1;

export function moveBounds(notes: readonly NoteView[], timeline: Timeline, vp: Viewport): Bounds {
  return { room: roomToMove(notes, timeline), rows: vp.rows };
}

export function drawnNote(from: Cell, to: Cell, lengthTicks: number, rows: Rows, grid: number): NoteLike | null {
  const pitch = pitchAt(from.row, rows);
  const startTick = snapDown(from.tick, grid);
  if (pitch === null || startTick < 0 || startTick >= lengthTicks) return null;
  const endTick = clamp(snapNearest(to.tick, grid), startTick + grid, lengthTicks);
  return { pitch, startTick, durationTicks: endTick - startTick };
}

type Drawing = Timeline & Pick<ProjectView, "notes">;

function drawnOnAFreeMoment(drawn: NoteLike | null, notes: readonly NoteView[], rows: Rows): NoteLike | null {
  return drawn && wouldDoubleAPadsHit(rows, notes, drawn.pitch, drawn.startTick) ? null : drawn;
}

export function dragPreview(drag: Drag, timeline: Drawing, vp: Viewport, grid: number): DragDeltas {
  const from = pointToCell(drag.origin, vp);
  const to = pointToCell(drag.current, vp);
  if (drag.kind === "draw") {
    return { draw: drawnOnAFreeMoment(drawnNote(from, to, timeline.lengthTicks, vp.rows, grid), timeline.notes, vp.rows) };
  }
  if (drag.kind === "move") return { move: moveDelta(drag.notes, from, to, grid, moveBounds(drag.notes, timeline, vp)) };
  if (drag.kind === "resize" && drag.grabbed) {
    return { resize: resizeDelta(drag.notes, drag.grabbed, from.tick, to.tick, grid) };
  }
  return {};
}

export const CLICK_SLOP = 3;
export const NEW_NOTE_VELOCITY = 100;

export const refOf = (n: NoteView): NoteRef => ({ clipId: n.clipId, noteId: n.noteId });

export function newNote(trackId: number, pitch: number, startTick: number, durationTicks: number): EditCommand {
  return { type: "addNote", trackId, pitch, startTick, durationTicks, velocity: NEW_NOTE_VELOCITY };
}

export function isClick(drag: Drag): boolean {
  return Math.hypot(drag.current.x - drag.origin.x, drag.current.y - drag.origin.y) < CLICK_SLOP;
}

export type GestureOutcome = { select: NoteRef[] } | { edit: EditCommand } | null;

type Editing = Pick<ProjectView, "lengthTicks" | "tracks" | "trackId" | "notes">;

function moveOutcome(notes: NoteRef[], { deltaTicks, deltaPlaces }: MoveDelta): GestureOutcome {
  if (deltaTicks === 0 && deltaPlaces === 0) return null;
  return { edit: { type: "moveNotes", notes, deltaTicks, deltaPitch: deltaPlaces } };
}

function resizeOutcome(notes: NoteRef[], deltaTicks: number): GestureOutcome {
  return deltaTicks === 0 ? null : { edit: { type: "resizeNotes", notes, deltaTicks } };
}

function drawOutcome(drawn: NoteLike | null | undefined, project: Editing): GestureOutcome {
  if (project.trackId === null || !drawn) return null;
  return { edit: newNote(project.trackId, drawn.pitch, drawn.startTick, drawn.durationTicks) };
}

function padIsHitAt(notes: readonly NoteView[], pitch: number, startTick: number): boolean {
  return notes.some((n) => n.pitch === pitch && n.startTick === startTick);
}

function wouldDoubleAPadsHit(rows: Rows, notes: readonly NoteView[], pitch: number, startTick: number): boolean {
  return rows.kind === "pads" && padIsHitAt(notes, pitch, startTick);
}

function addOutcome(click: Drag, project: Editing, vp: Viewport, grid: number): GestureOutcome {
  const from = pointToCell(click.origin, vp);
  const pitch = pitchAt(from.row, vp.rows);
  if (project.trackId === null || pitch === null) return null;
  const startTick = snapDown(from.tick, grid);
  if (wouldDoubleAPadsHit(vp.rows, project.notes, pitch, startTick)) return null;
  return { edit: newNote(project.trackId, pitch, startTick, grid) };
}

function clickOutcome(click: Drag, project: Editing, vp: Viewport, grid: number): GestureOutcome {
  if (click.additive) return null;
  if (!isDoubleClick(click)) return { select: [] };
  return addOutcome(click, project, vp, grid);
}

export function boxSelection(box: Drag, notes: readonly NoteView[], selection: readonly NoteRef[], vp: Viewport): NoteRef[] {
  const boxed = notesInBox(notes, box.origin, box.current, vp).map(refOf);
  const boxedKeys = noteKeys(boxed);
  const kept = box.additive ? selection.filter((s) => !boxedKeys.has(noteKey(s))) : [];
  return [...kept, ...boxed];
}

export function gestureOutcome(
  done: Drag,
  project: Editing,
  selection: readonly NoteRef[],
  vp: Viewport,
  grid: number,
): GestureOutcome {
  const effect = dragPreview(done, project, vp, grid);
  if (done.kind === "draw") return drawOutcome(effect.draw, project);
  const clicked = isClick(done);
  if (clicked && done.grabbed) return { select: [refOf(done.grabbed)] };
  if (effect.move) return moveOutcome(done.notes.map(refOf), effect.move);
  if (effect.resize !== undefined) return resizeOutcome(done.notes.map(refOf), effect.resize);
  if (clicked) return clickOutcome(done, project, vp, grid);
  return { select: boxSelection(done, project.notes, selection, vp) };
}

export type PressOutcome =
  | { kind: "ignore" }
  | { kind: "audition"; pitch: number }
  | { kind: "box" }
  | { kind: "draw" }
  | { kind: "toggle"; selection: NoteRef[] }
  | { kind: "move" | "resize"; notes: NoteView[]; grabbed: NoteView; select: NoteRef[] | null };

export function toggled(selection: readonly NoteRef[], note: NoteView): NoteRef[] {
  const isSelected = selection.some((s) => sameNote(s, note));
  return isSelected ? selection.filter((s) => !sameNote(s, note)) : [...selection, refOf(note)];
}

export function selectedNotes(notes: readonly NoteView[], selection: readonly NoteRef[]): NoteView[] {
  const selectedKeys = noteKeys(selection);
  return notes.filter((n) => selectedKeys.has(noteKey(n)));
}

export interface PressMode {
  shift: boolean;
  pencil: boolean;
}

function gutterPress(point: Point, vp: Viewport, pads: readonly { pitch: number }[] | null): PressOutcome {
  const pad = padAt(point, vp, pads);
  return pad ? { kind: "audition", pitch: pad.pitch } : { kind: "ignore" };
}

const emptyGridKind = (mode: PressMode): EmptyGridKind => (mode.pencil ? "draw" : "box");

function grab(hit: Hit<NoteView>, notes: readonly NoteView[], selection: readonly NoteRef[]): PressOutcome {
  const kind = hit.part === "end" ? "resize" : "move";
  const isSelected = selection.some((s) => sameNote(s, hit.note));
  if (isSelected) return { kind, notes: selectedNotes(notes, selection), grabbed: hit.note, select: null };
  return { kind, notes: [hit.note], grabbed: hit.note, select: [refOf(hit.note)] };
}

export function pressOutcome(
  point: Point,
  mode: PressMode,
  project: Pick<ProjectView, "notes">,
  selection: readonly NoteRef[],
  vp: Viewport,
  pads: readonly { pitch: number }[] | null,
): PressOutcome {
  if (inGutter(point)) return gutterPress(point, vp, pads);
  const hit = hitTest(project.notes, point, vp);
  if (!hit) return { kind: emptyGridKind(mode) };
  if (mode.shift) return { kind: "toggle", selection: toggled(selection, hit.note) };
  return grab(hit, project.notes, selection);
}

export interface DragEffect {
  landedNotes: NoteView[];
  heldAt: ClipEdge | null;
}

function edgeHolding(notes: readonly NoteView[], wantedTicks: number, room: Room, reach: Reach, timeline: Timeline): ClipEdge | null {
  if (wantedTicks > reach.latest) return edgeCrossed(notes, room.ahead + 1, timeline);
  if (wantedTicks < reach.earliest) return edgeCrossed(notes, room.back - 1, timeline);
  return null;
}

export function heldAt(drag: Drag, timeline: Timeline, vp: Viewport, grid: number): ClipEdge | null {
  if (drag.kind !== "move") return null;
  const wantedTicks = snapNearest(pointToCell(drag.current, vp).tick - pointToCell(drag.origin, vp).tick, grid);
  const room = roomToMove(drag.notes, timeline);
  return edgeHolding(drag.notes, wantedTicks, room, tickReach(room, grid), timeline);
}

export function dragEffect(drag: Drag | null, timeline: Drawing, vp: Viewport | null, grid: number): DragEffect | null {
  if (!drag || isEmptyGridGesture(drag) || !vp) return null;
  const effect = dragPreview(drag, timeline, vp, grid);
  return { landedNotes: drag.notes.map((note) => landed(note, effect, vp.rows)), heldAt: heldAt(drag, timeline, vp, grid) };
}

export function landed<T extends NoteLike>(note: T, effect: DragDeltas, rows: Rows): T {
  const place = placeOf(note.pitch, rows) + (effect.move?.deltaPlaces ?? 0);
  return {
    ...note,
    startTick: note.startTick + (effect.move?.deltaTicks ?? 0),
    pitch: pitchAtPlace(place, rows) ?? note.pitch,
    durationTicks: note.durationTicks + (effect.resize ?? 0),
  };
}

export function resizeDelta(
  selected: readonly NoteLike[],
  grabbed: NoteLike,
  fromTick: number,
  toTick: number,
  grid: number,
): number {
  const end = grabbed.startTick + grabbed.durationTicks;
  const travel = toTick - fromTick;
  let delta = snapNearest(end + travel, grid) - end;

  const shortest = lowest(selected.map((n) => n.durationTicks));
  const shortfall = Math.min(grid, shortest) - (shortest + delta);
  if (shortfall > 0) delta += snapUp(shortfall, grid);

  const againstTheDrag = Math.sign(delta) !== Math.sign(travel);
  return againstTheDrag ? 0 : delta;
}

export function duplicateShift(selected: readonly NoteLike[], grid: number): number {
  const start = lowest(selected.map((n) => n.startTick));
  const end = highest(selected.map((n) => n.startTick + n.durationTicks));
  return Math.max(1, Math.ceil((end - start) / grid)) * grid;
}

export interface PlacedNote extends NoteLike {
  velocity: number;
  lyric?: string;
}

export interface CopiedNote {
  pitch: number;
  offsetTicks: number;
  durationTicks: number;
  velocity: number;
  lyric?: string;
}

export const sungAs = (lyric: string | undefined): { lyric?: string } => (lyric ? { lyric } : {});

export function copyOf(selected: readonly PlacedNote[], grid: number): CopiedNote[] {
  const anchor = snapDown(lowest(selected.map((n) => n.startTick)), grid);
  return selected.map(({ pitch, startTick, durationTicks, velocity, lyric }) => ({
    pitch,
    offsetTicks: startTick - anchor,
    durationTicks,
    velocity,
    ...sungAs(lyric),
  }));
}

export function pasteAt(copied: readonly CopiedNote[], tick: number, grid: number): PlacedNote[] {
  const anchor = snapDown(tick, grid);
  return copied.map(({ pitch, offsetTicks, durationTicks, velocity, lyric }) => ({
    pitch,
    startTick: anchor + offsetTicks,
    durationTicks,
    velocity,
    ...sungAs(lyric),
  }));
}

export const MIN_VELOCITY = 1;
export const MAX_VELOCITY = 127;
export const VELOCITY_STEP = 10;

export function louder(notes: readonly { velocity: number }[], delta: number): number[] {
  return notes.map(({ velocity }) =>
    clamp(velocity + delta, Math.min(velocity, MIN_VELOCITY), Math.max(velocity, MAX_VELOCITY)),
  );
}
