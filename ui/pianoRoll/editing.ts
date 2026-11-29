// Piano-roll editing rules: snapping and how far a drag may go. Pure functions;
// the gestures in PianoRoll.tsx turn their results into core commands.

import { noteKey, noteKeys, sameNote, type EditCommand, type NoteRef, type NoteView, type ProjectView } from "../bridge";
import { highest, lowest } from "./extent";
import {
  hitTest,
  inGutter,
  notesInBox,
  padAt,
  pitchAt,
  pointToCell,
  rowOf,
  rowSpan,
  type Cell,
  type NoteLike,
  type Point,
  type Rows,
  type Viewport,
} from "./geometry";

/** The start of the grid step `tick` falls in. */
export function snapDown(tick: number, grid: number): number {
  return Math.floor(tick / grid) * grid;
}

/** The visible area notes must stay inside while being dragged. */
export interface Bounds {
  startTick: number;
  endTick: number;
  rows: Rows;
}

export interface MoveDelta {
  deltaTicks: number;
  deltaRows: number;
}

export interface DragDeltas {
  move?: MoveDelta;
  resize?: number;
}

const clamp = (value: number, low: number, high: number) => Math.min(Math.max(value, low), high);

/**
 * How far a drag from `from` to `to` moves `selected`: whole grid steps and
 * rows, stopped so every note still starts inside `bounds` and stays
 * within its rows.
 */
export function moveDelta(selected: readonly NoteLike[], from: Cell, to: Cell, grid: number, bounds: Bounds): MoveDelta {
  const starts = selected.map((n) => n.startTick);
  const rows = selected.map((n) => rowOf(n.pitch, bounds.rows));
  const { low, high } = rowSpan(bounds.rows);
  const earliest = Math.ceil((bounds.startTick - lowest(starts)) / grid) * grid;
  const latest = Math.floor((bounds.endTick - 1 - highest(starts)) / grid) * grid;
  const deltaTicks = clamp(Math.round((to.tick - from.tick) / grid) * grid, earliest, latest);
  const deltaRows = clamp(to.row - from.row, low - lowest(rows), high - highest(rows));
  return { deltaTicks, deltaRows };
}

export interface Drag {
  kind: "move" | "resize" | "box";
  origin: Point;
  current: Point;
  notes: NoteView[];
  grabbed?: NoteView;
  additive: boolean;
}

export function moveBounds(lengthTicks: number, vp: Viewport): Bounds {
  return { startTick: 0, endTick: lengthTicks, rows: vp.rows };
}

export function dragPreview(drag: Drag, lengthTicks: number, vp: Viewport, grid: number): DragDeltas {
  const from = pointToCell(drag.origin, vp);
  const to = pointToCell(drag.current, vp);
  if (drag.kind === "move") return { move: moveDelta(drag.notes, from, to, grid, moveBounds(lengthTicks, vp)) };
  if (drag.kind === "resize" && drag.grabbed) {
    return { resize: resizeDelta(drag.notes, drag.grabbed, from.tick, to.tick, grid) };
  }
  return {};
}

export const CLICK_SLOP = 3;
export const NEW_NOTE_VELOCITY = 100;

export const refOf = (n: NoteView): NoteRef => ({ clipId: n.clipId, noteId: n.noteId });

export function newNote(trackId: number, pitch: number, startTick: number, grid: number): EditCommand {
  return { type: "addNote", trackId, pitch, startTick, durationTicks: grid, velocity: NEW_NOTE_VELOCITY };
}

export function isClick(drag: Drag): boolean {
  return Math.hypot(drag.current.x - drag.origin.x, drag.current.y - drag.origin.y) < CLICK_SLOP;
}

export type GestureOutcome = { select: NoteRef[] } | { edit: EditCommand } | null;

type Editing = Pick<ProjectView, "lengthTicks" | "trackId" | "notes">;

function moveOutcome(notes: NoteRef[], { deltaTicks, deltaRows }: MoveDelta): GestureOutcome {
  if (deltaTicks === 0 && deltaRows === 0) return null;
  return { edit: { type: "moveNotes", notes, deltaTicks, deltaPitch: deltaRows } };
}

function resizeOutcome(notes: NoteRef[], deltaTicks: number): GestureOutcome {
  return deltaTicks === 0 ? null : { edit: { type: "resizeNotes", notes, deltaTicks } };
}

function addOutcome(click: Drag, project: Editing, view: Viewport, grid: number): GestureOutcome {
  const from = pointToCell(click.origin, view);
  const pitch = pitchAt(from.row, view.rows);
  if (click.additive || project.trackId === null || pitch === null) return null;
  return { edit: newNote(project.trackId, pitch, snapDown(from.tick, grid), grid) };
}

export function boxSelection(box: Drag, notes: readonly NoteView[], selection: readonly NoteRef[], view: Viewport): NoteRef[] {
  const boxed = notesInBox(notes, box.origin, box.current, view).map(refOf);
  const boxedKeys = noteKeys(boxed);
  const kept = box.additive ? selection.filter((s) => !boxedKeys.has(noteKey(s))) : [];
  return [...kept, ...boxed];
}

export function gestureOutcome(
  done: Drag,
  project: Editing,
  selection: readonly NoteRef[],
  grid: number,
  view: Viewport,
): GestureOutcome {
  const clicked = isClick(done);
  const effect = dragPreview(done, project.lengthTicks, view, grid);
  const refs = done.notes.map(refOf);
  if (clicked && done.grabbed) return { select: [refOf(done.grabbed)] };
  if (effect.move) return moveOutcome(refs, effect.move);
  if (effect.resize !== undefined) return resizeOutcome(refs, effect.resize);
  if (clicked) return addOutcome(done, project, view, grid);
  return { select: boxSelection(done, project.notes, selection, view) };
}

export type PressOutcome =
  | { kind: "ignore" }
  | { kind: "audition"; pitch: number }
  | { kind: "box" }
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

export function pressOutcome(
  point: Point,
  shiftKey: boolean,
  project: Pick<ProjectView, "notes">,
  selection: readonly NoteRef[],
  vp: Viewport,
  pads: readonly { pitch: number }[] | null,
): PressOutcome {
  if (inGutter(point)) {
    const pad = padAt(point, vp, pads);
    return pad ? { kind: "audition", pitch: pad.pitch } : { kind: "ignore" };
  }
  const hit = hitTest(project.notes, point, vp);
  if (!hit) return { kind: "box" };
  if (shiftKey) return { kind: "toggle", selection: toggled(selection, hit.note) };
  const isSelected = selection.some((s) => sameNote(s, hit.note));
  return {
    kind: hit.part === "end" ? "resize" : "move",
    notes: isSelected ? selectedNotes(project.notes, selection) : [hit.note],
    grabbed: hit.note,
    select: isSelected ? null : [refOf(hit.note)],
  };
}

export function dragEffect(drag: Drag | null, lengthTicks: number, vp: Viewport | null, grid: number): { landedNotes: NoteView[] } | null {
  if (!drag || drag.kind === "box" || !vp) return null;
  const effect = dragPreview(drag, lengthTicks, vp, grid);
  return { landedNotes: drag.notes.map((note) => landed(note, effect, vp.rows)) };
}

export function landed<T extends NoteLike>(note: T, effect: DragDeltas, rows: Rows): T {
  const row = rowOf(note.pitch, rows) + (effect.move?.deltaRows ?? 0);
  return {
    ...note,
    startTick: note.startTick + (effect.move?.deltaTicks ?? 0),
    pitch: pitchAt(row, rows) ?? note.pitch,
    durationTicks: note.durationTicks + (effect.resize ?? 0),
  };
}

/**
 * How much a drag of the `grabbed` note's end from `fromTick` to `toTick`
 * changes every selected length. The grabbed end lands on the grid line
 * nearest the pointer, so a note that ends off the grid can be brought onto
 * it. No note ends up shorter than one grid step (or than its own length, if
 * it is already shorter), and a drag never changes length against its direction.
 */
export function resizeDelta(
  selected: readonly NoteLike[],
  grabbed: NoteLike,
  fromTick: number,
  toTick: number,
  grid: number,
): number {
  const end = grabbed.startTick + grabbed.durationTicks;
  const travel = toTick - fromTick;
  let delta = Math.round((end + travel) / grid) * grid - end;

  const shortest = lowest(selected.map((n) => n.durationTicks));
  const shortfall = Math.min(grid, shortest) - (shortest + delta);
  if (shortfall > 0) delta += Math.ceil(shortfall / grid) * grid;

  const againstTheDrag = Math.sign(delta) !== Math.sign(travel);
  return againstTheDrag ? 0 : delta;
}

/**
 * How much later a duplicate of `selected` goes: the length of the selection
 * (its first start to its last end), rounded up to whole grid steps and at
 * least one. Every copy moves by this, so notes off the grid keep their feel
 * and duplicating again repeats the phrase evenly.
 */
export function duplicateShift(selected: readonly NoteLike[], grid: number): number {
  const start = lowest(selected.map((n) => n.startTick));
  const end = highest(selected.map((n) => n.startTick + n.durationTicks));
  return Math.max(1, Math.ceil((end - start) / grid)) * grid;
}

/** A note as it is added: where it starts, and how it sounds. */
export interface PlacedNote extends NoteLike {
  velocity: number;
}

/** A copied note: how it sounds, and how far it starts after the anchor of what was copied with it. */
export interface CopiedNote {
  pitch: number;
  offsetTicks: number;
  durationTicks: number;
  velocity: number;
}

/**
 * `selected` as it is kept for pasting. The anchor is the grid step the
 * earliest note starts in, so a phrase that starts off the grid is pasted as
 * far off it.
 */
export function copyOf(selected: readonly PlacedNote[], grid: number): CopiedNote[] {
  const anchor = snapDown(lowest(selected.map((n) => n.startTick)), grid);
  return selected.map(({ pitch, startTick, durationTicks, velocity }) => ({
    pitch,
    offsetTicks: startTick - anchor,
    durationTicks,
    velocity,
  }));
}

/**
 * The notes a paste of `copied` adds: its anchor goes to the grid step `tick`
 * falls in (never later than `tick`, so a paste at a playhead that is inside
 * the project starts inside it).
 */
export function pasteAt(copied: readonly CopiedNote[], tick: number, grid: number): PlacedNote[] {
  const anchor = snapDown(tick, grid);
  return copied.map(({ pitch, offsetTicks, durationTicks, velocity }) => ({
    pitch,
    startTick: anchor + offsetTicks,
    durationTicks,
    velocity,
  }));
}

/** The quietest and loudest a note can be set to by hand. (0, which the core allows, would be a note that does not sound.) */
export const MIN_VELOCITY = 1;
export const MAX_VELOCITY = 127;
/** How much louder or quieter one press of the velocity keys makes a note. */
export const VELOCITY_STEP = 10;

/**
 * The velocity each of `notes` has once made `delta` louder (quieter if
 * negative), each stopping at its limit. A note already beyond a limit (a
 * silent one from a file) is not pulled back to it by a step the other way.
 */
export function louder(notes: readonly { velocity: number }[], delta: number): number[] {
  return notes.map(({ velocity }) =>
    clamp(velocity + delta, Math.min(velocity, MIN_VELOCITY), Math.max(velocity, MAX_VELOCITY)),
  );
}
