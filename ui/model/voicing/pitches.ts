export type Pitch = number;
export type PitchClass = number;

export const OCTAVE = 12;
export const MAJOR_SCALE: readonly PitchClass[] = [0, 2, 4, 5, 7, 9, 11];
export const NATURAL_MINOR_SCALE: readonly PitchClass[] = [0, 2, 3, 5, 7, 8, 10];
const HIGHEST_PITCH = 127;

const LETTERS: Readonly<Record<string, PitchClass>> = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 };
const ACCIDENTALS: Readonly<Record<string, number>> = { "": 0, "#": 1, b: -1 };
const NOTE_NAME = /^([A-G])(#|b|)(-?\d)$/;

export const spreadOf = (lowToHigh: readonly Pitch[]): number => lowToHigh[lowToHigh.length - 1] - lowToHigh[0];

export const isDoubled = (pitches: readonly Pitch[]): boolean => new Set(pitches.map(pitchClassOf)).size < pitches.length;

export const pitchClassOf = (pitch: Pitch): PitchClass => ((pitch % OCTAVE) + OCTAVE) % OCTAVE;

export function letterClassOf(letter: string, accidental: string): PitchClass {
  return pitchClassOf(LETTERS[letter] + ACCIDENTALS[accidental]);
}

export function pitchOf(name: string): Pitch | null {
  const parts = NOTE_NAME.exec(name.trim());
  if (!parts) return null;
  const pitch = (Number(parts[3]) + 1) * OCTAVE + LETTERS[parts[1]] + ACCIDENTALS[parts[2]];
  return pitch >= 0 && pitch <= HIGHEST_PITCH ? pitch : null;
}
