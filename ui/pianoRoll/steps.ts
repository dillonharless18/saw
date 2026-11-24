// The step grid's rules: a drum track's hits against the Grid setting's
// steps. A hit belongs to the step it starts in, wherever in it that is.

import { snapDown } from "./editing";
import type { NoteLike } from "./geometry";

/**
 * The steps a drag covers: each step `grid` ticks long from the one
 * `fromTick` is in to the one `toTick` is in, in order of time, kept to the
 * steps that begin inside a project `lengthTicks` long.
 */
export function stepsBetween(fromTick: number, toTick: number, grid: number, lengthTicks: number): number[] {
  const lastStep = snapDown(Math.max(lengthTicks - 1, 0), grid);
  const within = (tick: number) => Math.min(Math.max(snapDown(tick, grid), 0), lastStep);
  const [first, last] = [within(Math.min(fromTick, toTick)), within(Math.max(fromTick, toTick))];
  const steps: number[] = [];
  for (let step = first; step <= last; step += grid) steps.push(step);
  return steps;
}

/** Whether `note` is a hit on `pitch` that starts in the step at `step`. */
const startsIn = (note: NoteLike, pitch: number, step: number, grid: number) =>
  note.pitch === pitch && note.startTick >= step && note.startTick < step + grid;

/** Of `steps`, those with no hit on `pitch` yet: where a painting drag puts one. */
export function stepsToFill(notes: readonly NoteLike[], pitch: number, steps: readonly number[], grid: number): number[] {
  return steps.filter((step) => !notes.some((note) => startsIn(note, pitch, step, grid)));
}

/** The hits on `pitch` that start in any of `steps`: what a clearing drag takes away. */
export function hitsToClear<T extends NoteLike>(notes: readonly T[], pitch: number, steps: readonly number[], grid: number): T[] {
  return notes.filter((note) => steps.some((step) => startsIn(note, pitch, step, grid)));
}

/** A hit as the step grid draws it and takes a press on it: one step wide from where it starts. */
export function asStep<T extends NoteLike>(note: T, grid: number): T {
  return { ...note, durationTicks: grid };
}
