import { OCTAVE, pitchClassOf, type PitchClass } from "../voicing/pitches";
import type { Key } from "../voicing/rewrites";
import type { DegreeName } from "./schemata";

const MAJOR_STEPS = [0, 2, 4, 5, 7, 9, 11];
const MINOR_STEPS = [0, 2, 3, 5, 7, 8, 10];
const SEVENTH = 7;
const SIXTH = 6;
const RAISED = 1;

interface Degree {
  step: number;
  shift: number;
}

const DEGREE = /^(#|b|)([1-7])$/;

export function degreeOf(name: DegreeName): Degree {
  const read = DEGREE.exec(name);
  if (!read) throw new Error(`not a degree: ${name}`);
  return { step: Number(read[2]), shift: read[1] === "#" ? 1 : read[1] === "b" ? -1 : 0 };
}

const stepsOf = (key: Key) => (key.minor ? MINOR_STEPS : MAJOR_STEPS);

const scalePitchClass = (key: Key, { step, shift }: Degree) => pitchClassOf(key.tonic + stepsOf(key)[step - 1] + shift);

const isMinorSeventh = (key: Key, degree: Degree) => key.minor && degree.step === SEVENTH && degree.shift === 0;

export function heardAs(key: Key, name: DegreeName): PitchClass[] {
  const degree = degreeOf(name);
  const pitchClass = scalePitchClass(key, degree);
  return isMinorSeventh(key, degree) ? [pitchClass, pitchClassOf(pitchClass + RAISED)] : [pitchClass];
}

export function writtenAs(key: Key, name: DegreeName, next: DegreeName | null): PitchClass {
  const degree = degreeOf(name);
  const pitchClass = scalePitchClass(key, degree);
  const leads = next !== null && degreeOf(next).step !== SIXTH;
  return isMinorSeventh(key, degree) && leads ? pitchClassOf(pitchClass + RAISED) : pitchClass;
}

export const keyPitchClasses = (key: Key): PitchClass[] => [
  ...stepsOf(key).map((step) => pitchClassOf(key.tonic + step)),
  ...(key.minor ? [pitchClassOf(key.tonic + MINOR_STEPS[SEVENTH - 1] + RAISED)] : []),
];

export const EVERY_KEY: readonly Key[] = [false, true].flatMap((minor) => Array.from({ length: OCTAVE }, (_, tonic) => ({ tonic, minor })));

export const sameKey = (one: Key, other: Key) => one.tonic === other.tonic && one.minor === other.minor;
