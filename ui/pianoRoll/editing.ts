// Piano-roll editing rules: snapping and how far a drag may go. Pure functions;
// the gestures in PianoRoll.tsx turn their results into core commands.

import type { NoteLike } from "./geometry";

/** The start of the grid step `tick` falls in. */
export function snapDown(tick: number, grid: number): number {
  return Math.floor(tick / grid) * grid;
}

/** A tick and pitch under the pointer (see `pointToCell`). */
export interface Cell {
  tick: number;
  pitch: number;
}

/** The visible area notes must stay inside while being dragged. */
export interface Bounds {
  startTick: number;
  endTick: number;
  lowPitch: number;
  highPitch: number;
}

export interface MoveDelta {
  deltaTicks: number;
  deltaPitch: number;
}

const clamp = (value: number, low: number, high: number) => Math.min(Math.max(value, low), high);

/**
 * How far a drag from `from` to `to` moves `selected`: whole grid steps and
 * semitones, stopped so every note still starts inside `bounds` and stays
 * within its pitch range.
 */
export function moveDelta(selected: readonly NoteLike[], from: Cell, to: Cell, grid: number, bounds: Bounds): MoveDelta {
  const starts = selected.map((n) => n.startTick);
  const pitches = selected.map((n) => n.pitch);
  const earliest = Math.ceil((bounds.startTick - Math.min(...starts)) / grid) * grid;
  const latest = Math.floor((bounds.endTick - 1 - Math.max(...starts)) / grid) * grid;
  const deltaTicks = clamp(Math.round((to.tick - from.tick) / grid) * grid, earliest, latest);
  const deltaPitch = clamp(
    to.pitch - from.pitch,
    bounds.lowPitch - Math.min(...pitches),
    bounds.highPitch - Math.max(...pitches),
  );
  return { deltaTicks, deltaPitch };
}

/**
 * How much a drag of a note's end from `fromTick` to `toTick` changes every
 * selected length: whole grid steps, never shrinking a note below one step
 * (or below its own length, if it is already shorter).
 */
export function resizeDelta(selected: readonly NoteLike[], fromTick: number, toTick: number, grid: number): number {
  const shortest = Math.min(...selected.map((n) => n.durationTicks));
  const mostShrink = Math.ceil((Math.min(grid, shortest) - shortest) / grid) * grid;
  const delta = Math.max(Math.round((toTick - fromTick) / grid) * grid, mostShrink);
  return delta || 0; // no -0
}
