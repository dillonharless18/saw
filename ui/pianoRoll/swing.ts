import type { EditCommand, NoteRef, Tick } from "../bridge";

export const FIRST_SWING_PERCENT = 60;
const LEAST_SWING_PERCENT = 50;
const MOST_SWING_PERCENT = 75;

const SWING_STEPS: ReadonlyMap<Tick, string> = new Map([
  [480, "1/8"],
  [240, "1/16"],
]);

export const swingStepName = (grid: Tick): string | null => SWING_STEPS.get(grid) ?? null;

export function swingPercentTyped(typed: string): number | null {
  const trimmed = typed.trim();
  if (!/^\d+$/.test(trimmed)) return null;
  const percent = Number(trimmed);
  return percent >= LEAST_SWING_PERCENT && percent <= MOST_SWING_PERCENT ? percent : null;
}

export function swingCommand(notes: readonly NoteRef[], grid: Tick, percent: number): EditCommand | null {
  if (notes.length === 0 || swingStepName(grid) === null) return null;
  return { type: "swingNotes", notes: [...notes], stepTicks: grid, percent };
}

export const SWING_RANGE_WORDS = `${LEAST_SWING_PERCENT} (straight) to ${MOST_SWING_PERCENT}`;
