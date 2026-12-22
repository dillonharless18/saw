import type { EditCommand, KeptTone, NoteRef, Tick } from "../bridge";
import { STEP_TICKS } from "../model/toolRequests";

export const FIRST_SWING_PERCENT = 60;
const LEAST_SWING_PERCENT = 50;
const MOST_SWING_PERCENT = 75;

const SWING_STEP_NAMES = ["1/8", "1/16"] as const;
const SWING_STEPS: ReadonlyMap<Tick, string> = new Map(SWING_STEP_NAMES.map((name) => [STEP_TICKS[name], name]));
export const SWING_STEPS_WORDS = SWING_STEP_NAMES.join(" or ");

export const swingStepName = (grid: Tick): string | null => SWING_STEPS.get(grid) ?? null;

export function swingPercentTyped(typed: string): number | null {
  const trimmed = typed.trim();
  if (!/^\d+$/.test(trimmed)) return null;
  const percent = Number(trimmed);
  return percent >= LEAST_SWING_PERCENT && percent <= MOST_SWING_PERCENT ? percent : null;
}

export const swingWithin = (percent: number): number => Math.min(MOST_SWING_PERCENT, Math.max(LEAST_SWING_PERCENT, Math.round(percent)));

export type ToneSwingKept = Pick<KeptTone, "swing" | "swingOn">;

export function swingStart(tone: ToneSwingKept | null, lastUsed: number): number {
  if (tone === null || tone.swing === null) return lastUsed;
  return tone.swingOn ? swingWithin(tone.swing.percent) : LEAST_SWING_PERCENT;
}

export function swingCommand(notes: readonly NoteRef[], grid: Tick, percent: number): EditCommand | null {
  if (notes.length === 0 || swingStepName(grid) === null) return null;
  return { type: "swingNotes", notes: [...notes], stepTicks: grid, percent };
}

export const SWING_RANGE_WORDS = `${LEAST_SWING_PERCENT} (straight) to ${MOST_SWING_PERCENT}`;
