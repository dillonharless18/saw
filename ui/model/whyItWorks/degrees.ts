import type { Chord } from "../voicing/chords";
import { pitchClassOf, type PitchClass } from "../voicing/pitches";
import { MAJOR_THIRD, MINOR_THIRD, type Key } from "../voicing/rewrites";

export const TONIC = 0;
export const SUPERTONIC = 2;
export const DOMINANT = 7;

export const degreeOf = (chord: Chord, key: Key): PitchClass => pitchClassOf(chord.root - key.tonic);

export const hasMajorThird = (chord: Chord): boolean => chord.quality.intervals.includes(MAJOR_THIRD);
export const hasMinorThird = (chord: Chord): boolean => chord.quality.intervals.includes(MINOR_THIRD) && !hasMajorThird(chord);

export const isDominantChord = (chord: Chord, key: Key): boolean => degreeOf(chord, key) === DOMINANT && hasMajorThird(chord);
export const isTonicChord = (chord: Chord, key: Key): boolean => degreeOf(chord, key) === TONIC && (key.minor ? hasMinorThird(chord) : hasMajorThird(chord));
