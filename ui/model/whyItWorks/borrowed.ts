import { toneClassesOf } from "../voicing/chords";
import { pitchClassOf, type PitchClass } from "../voicing/pitches";
import type { Key } from "../voicing/rewrites";
import { DOMINANT, rootDegreeOf } from "./degrees";
import type { PlacedChord } from "./progression";

const MAJOR_SCALE: readonly PitchClass[] = [0, 2, 4, 5, 7, 9, 11];
const NATURAL_MINOR_SCALE: readonly PitchClass[] = [0, 2, 3, 5, 7, 8, 10];

export interface Borrowed {
  placed: PlacedChord;
  outside: PitchClass[];
}

const inScale = (scale: readonly PitchClass[], key: Key) => (tone: PitchClass) => scale.includes(pitchClassOf(tone - key.tonic));

export function borrowedChords(progression: readonly PlacedChord[], key: Key): Borrowed[] {
  if (key.minor) return [];
  return progression.flatMap((placed) => {
    if (rootDegreeOf(placed.chord, key) === DOMINANT) return [];
    const tones = toneClassesOf(placed.chord);
    const outside = tones.filter((tone) => !inScale(MAJOR_SCALE, key)(tone));
    return outside.length > 0 && tones.every(inScale(NATURAL_MINOR_SCALE, key)) ? [{ placed, outside }] : [];
  });
}
