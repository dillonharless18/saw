import type { KnobView } from "./bridge";
import { frequencyInWords } from "./frequencyScale";

export type KnobShape = Pick<KnobView, "unit" | "least" | "most" | "logarithmic" | "valueNames">;

const MOST_WHOLE_UNITS = 1000;
const STEPS_ALONG = 100;
const FINEST = 1e-5;
const WHOLE_UNITS_FROM = 10;
const HZ_IN_A_KHZ = 1000;
const OFF_THE_LANE = -1;

export const isStepped = (knob: KnobShape): boolean => knob.valueNames.length > 0;

const lastStep = (knob: KnobShape) => knob.valueNames.length - 1;

const clampedPosition = (position: number) => Math.min(1, Math.max(0, position));

export function valueAt(knob: KnobShape, position: number): number {
  const along = clampedPosition(position);
  if (isStepped(knob)) return Math.round(along * lastStep(knob));
  if (knob.logarithmic) return knob.least * (knob.most / knob.least) ** along;
  return knob.least + along * (knob.most - knob.least);
}

export function positionOf(knob: KnobShape, value: number): number {
  if (isStepped(knob)) return lastStep(knob) === 0 ? 0 : value / lastStep(knob);
  if (knob.logarithmic) return value <= 0 ? OFF_THE_LANE : Math.log(value / knob.least) / Math.log(knob.most / knob.least);
  return (value - knob.least) / (knob.most - knob.least);
}

const inWholeUnits = (span: number) => Number.isInteger(span) && span >= WHOLE_UNITS_FROM && span <= MOST_WHOLE_UNITS;

export function positionStep(knob: KnobShape): number {
  if (isStepped(knob)) return 1 / Math.max(1, lastStep(knob));
  const span = knob.most - knob.least;
  return !knob.logarithmic && inWholeUnits(span) ? 1 / span : 1 / STEPS_ALONG;
}

export const positionFine = (knob: KnobShape): number => (isStepped(knob) || (!knob.logarithmic && inWholeUnits(knob.most - knob.least)) ? positionStep(knob) : FINEST);

const numberShown = (knob: KnobShape, value: number) => (knob.most - knob.least >= WHOLE_UNITS_FROM ? Math.round(value) : Number(value.toFixed(2)));

const withUnit = (number: number, unit: string) => (unit === "" || unit === "%" ? `${number}${unit}` : `${number} ${unit}`);

export function knobReads(knob: KnobShape, value: number): string {
  if (isStepped(knob)) return knob.valueNames[Math.round(value)] ?? "";
  if (knob.unit === "Hz") return frequencyInWords(value);
  return withUnit(numberShown(knob, value), knob.unit);
}

const TYPED_NUMBER = /^(-?\d+(?:\.\d+)?)\s*(k?)\s*(.*)$/i;

function numberTyped(knob: KnobShape, text: string): number | null {
  const parts = TYPED_NUMBER.exec(text);
  if (!parts) return null;
  const [, number, thousands, unit] = parts;
  if (unit !== "" && unit.toLowerCase() !== knob.unit.toLowerCase()) return null;
  return Number(number) * (thousands === "" ? 1 : HZ_IN_A_KHZ);
}

export function knobTyped(knob: KnobShape, text: string): number | null {
  const typed = text.trim();
  if (isStepped(knob)) {
    const step = knob.valueNames.findIndex((name) => name.toLowerCase() === typed.toLowerCase());
    return step === -1 ? null : positionOf(knob, step);
  }
  const value = numberTyped(knob, typed);
  return value === null ? null : positionOf(knob, value);
}
