import type { KnobView } from "./bridge";
import { frequencyInWords } from "./frequencyScale";

export type KnobShape = Pick<KnobView, "unit" | "least" | "most" | "logarithmic" | "valueNames">;

const MOST_WHOLE_UNITS = 1000;
const STEPS_ALONG = 100;
const FINEST = 1e-5;
const WHOLE_UNITS_FROM = 10;
const HZ_IN_A_KHZ = 1000;
const HZ = "hz";
const OFF_THE_LANE = -1;

export const NO_KNOB: KnobShape & Pick<KnobView, "value"> = { unit: "", least: 0, most: 1, logarithmic: false, valueNames: [], value: 0 };

export const ON_OR_OFF = "on or off";
const OFF_THEN_ON: readonly string[] = ["off", "on"];

const isSwitch = (knob: KnobShape) => knob.valueNames.length === 0 && knob.unit === ON_OR_OFF;

const stepNames = (knob: KnobShape): readonly string[] => (isSwitch(knob) ? OFF_THEN_ON : knob.valueNames);

export const isStepped = (knob: KnobShape): boolean => stepNames(knob).length > 0;

const isLogarithmic = (knob: KnobShape): boolean => knob.logarithmic && knob.least > 0 && knob.most > knob.least;

const lastStep = (knob: KnobShape) => (isSwitch(knob) ? knob.most - knob.least : knob.valueNames.length - 1);

const clampedPosition = (position: number) => Math.min(1, Math.max(0, position));

export function valueAt(knob: KnobShape, position: number): number {
  const along = clampedPosition(position);
  if (isStepped(knob)) return knob.least + Math.round(along * lastStep(knob));
  if (isLogarithmic(knob)) return knob.least * (knob.most / knob.least) ** along;
  return knob.least + along * (knob.most - knob.least);
}

export function positionOf(knob: KnobShape, value: number): number {
  if (isStepped(knob)) return lastStep(knob) === 0 ? 0 : (value - knob.least) / lastStep(knob);
  if (isLogarithmic(knob)) return value <= 0 ? OFF_THE_LANE : Math.log(value / knob.least) / Math.log(knob.most / knob.least);
  return (value - knob.least) / (knob.most - knob.least);
}

const inWholeUnits = (span: number) => Number.isInteger(span) && span >= WHOLE_UNITS_FROM && span <= MOST_WHOLE_UNITS;

export function positionStep(knob: KnobShape): number {
  if (isStepped(knob)) return 1 / Math.max(1, lastStep(knob));
  const span = knob.most - knob.least;
  return !isLogarithmic(knob) && inWholeUnits(span) ? 1 / span : 1 / STEPS_ALONG;
}

export const positionFine = (knob: KnobShape): number => (isStepped(knob) || (!isLogarithmic(knob) && inWholeUnits(knob.most - knob.least)) ? positionStep(knob) : FINEST);

const numberShown = (knob: KnobShape, value: number) => (knob.most - knob.least >= WHOLE_UNITS_FROM ? Math.round(value) : Number(value.toFixed(2)));

const withUnit = (number: number, unit: string) => (unit === "" || unit === "%" ? `${number}${unit}` : `${number} ${unit}`);

export function knobReads(knob: KnobShape, value: number): string {
  if (isSwitch(knob)) return OFF_THEN_ON[value > knob.least ? 1 : 0];
  if (isStepped(knob)) return knob.valueNames[Math.round(value - knob.least)] ?? "";
  if (knob.unit === "Hz") return frequencyInWords(value);
  return withUnit(numberShown(knob, value), knob.unit);
}

const TYPED_NUMBER = /^(-?\d+(?:\.\d+)?)\s*(k?)\s*(.*)$/i;

function numberTyped(knob: KnobShape, text: string): number | null {
  const parts = TYPED_NUMBER.exec(text);
  if (!parts) return null;
  const [, number, kilo, unit] = parts;
  const inHz = knob.unit.toLowerCase() === HZ;
  if (kilo !== "" && !inHz) return null;
  if (unit !== "" && unit.toLowerCase() !== knob.unit.toLowerCase()) return null;
  return Number(number) * (kilo === "" ? 1 : HZ_IN_A_KHZ);
}

function stepTyped(knob: KnobShape, typed: string): number | null {
  const step = stepNames(knob).findIndex((name) => name.toLowerCase() === typed.toLowerCase());
  if (step === -1) return null;
  return isSwitch(knob) && step > 0 ? knob.most : knob.least + step;
}

export function knobTyped(knob: KnobShape, text: string): number | null {
  const typed = text.trim();
  const value = isStepped(knob) ? stepTyped(knob, typed) : numberTyped(knob, typed);
  return value === null ? null : positionOf(knob, value);
}
