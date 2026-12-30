import type { Chord } from "../voicing/chords";
import { pitchClassOf, type PitchClass } from "../voicing/pitches";
import { MAJOR_THIRD, MINOR_THIRD, type Key } from "../voicing/rewrites";

export const TONIC = 0;
export const SUPERTONIC = 2;
export const DOMINANT = 7;
const MINOR_SEVENTH = 10;
const MAJOR_SEVENTH = 11;
const SIXTH = 9;

export const rootDegreeOf = (chord: Chord, key: Key): PitchClass => pitchClassOf(chord.root - key.tonic);

const has = (chord: Chord, interval: number) => chord.quality.intervals.includes(interval);

export const hasMajorThird = (chord: Chord): boolean => has(chord, MAJOR_THIRD);
export const hasMinorThird = (chord: Chord): boolean => has(chord, MINOR_THIRD) && !hasMajorThird(chord);

export const isDominantChord = (chord: Chord, key: Key): boolean => rootDegreeOf(chord, key) === DOMINANT && hasMajorThird(chord);
export const isTonicChord = (chord: Chord, key: Key): boolean => rootDegreeOf(chord, key) === TONIC && (key.minor ? hasMinorThird(chord) : hasMajorThird(chord));

export const isDominantSeventh = (chord: Chord, key: Key): boolean => isDominantChord(chord, key) && has(chord, MINOR_SEVENTH);
export const isTwoSeventh = (chord: Chord, key: Key): boolean => rootDegreeOf(chord, key) === SUPERTONIC && hasMinorThird(chord) && has(chord, MINOR_SEVENTH);
export const isTonicSeventhOrSixth = (chord: Chord, key: Key): boolean =>
  isTonicChord(chord, key) && (key.minor ? has(chord, MINOR_SEVENTH) : has(chord, MAJOR_SEVENTH) || has(chord, SIXTH));
