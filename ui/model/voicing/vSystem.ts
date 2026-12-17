import { OCTAVE, pitchClassOf, type Pitch } from "./pitches";

export type VoicingGroup = number;

type Voice = "B" | "T" | "A" | "S";

const VOICES_LOW_TO_HIGH: readonly Voice[] = ["B", "T", "A", "S"];

const FORMULA_ROWS: ReadonlyArray<readonly [VoicingGroup, string]> = [
  [1, "BTAS"],
  [2, "TABS"],
  [3, "ABTS"],
  [4, "STBA"],
  [5, "BATS"],
  [8, "TBSA"],
];

type WideGap = "bassTenor" | "tenorAlto" | "altoSoprano";

const WIDENED: Readonly<Record<WideGap, Readonly<Partial<Record<VoicingGroup, VoicingGroup>>>>> = {
  bassTenor: { 1: 6, 2: 7, 3: 12 },
  tenorAlto: { 1: 13, 2: 10 },
  altoSoprano: { 1: 14, 2: 9, 4: 11 },
};

const GAPS: readonly WideGap[] = ["bassTenor", "tenorAlto", "altoSoprano"];

const rotations = (formula: string): string[] => [...formula].map((_, at) => formula.slice(at) + formula.slice(0, at));

function formulaOf(lowToHigh: readonly Pitch[]): string {
  return lowToHigh
    .map((pitch, at) => ({ voice: VOICES_LOW_TO_HIGH[at], pitchClass: pitchClassOf(pitch) }))
    .sort((one, other) => one.pitchClass - other.pitchClass)
    .map(({ voice }) => voice)
    .join("");
}

const rowGroupOf = (formula: string): VoicingGroup =>
  FORMULA_ROWS.find(([, row]) => rotations(row).includes(formula))?.[0] ?? Number.NaN;

const hasFourPitchClasses = (pitches: readonly Pitch[]) => pitches.length === 4 && new Set(pitches.map(pitchClassOf)).size === 4;

export function voicingGroupOf(pitches: readonly Pitch[]): VoicingGroup | null {
  if (!hasFourPitchClasses(pitches)) return null;
  const lowToHigh = [...pitches].sort((one, other) => one - other);
  const group = rowGroupOf(formulaOf(lowToHigh));
  const wide = GAPS.filter((_, at) => lowToHigh[at + 1] - lowToHigh[at] > OCTAVE);
  const twoOctavesOrMore = lowToHigh.some((pitch, at) => at > 0 && pitch - lowToHigh[at - 1] > 2 * OCTAVE);
  if (wide.length === 0) return group;
  if (wide.length > 1 || twoOctavesOrMore) return null;
  return WIDENED[wide[0]][group] ?? null;
}

export const groupName = (group: VoicingGroup | null): string => (group === null ? "no group" : `V-${group}`);
