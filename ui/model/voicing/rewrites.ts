import { chordName, chordWithRootIn, qualityOf, rootsFrom, toneClassesOf, type Chord, type Quality } from "./chords";
import { pitchClassOf, type Pitch, type PitchClass } from "./pitches";

export type Rewrite = { chord: Chord } | { leftAlone: string };

const MINOR_THIRD = 3;
const MAJOR_THIRD = 4;
const TRITONE = 6;
const FIFTH = 7;
const MAJOR_SECOND = 2;
const MINOR_SEVENTH = 10;
const HALF_STEP = 1;
const VOICES_BELOW = 3;

const known = (suffix: string): Quality => {
  const found = qualityOf(suffix);
  if (!found) throw new Error(`no chord quality "${suffix}"`);
  return found;
};

const SIXTH = known("6");
const MINOR_SIXTH = known("m6");
const DIMINISHED_SEVENTH = known("dim7");
const DOMINANT_SEVENTH = known("7");
const MAJOR_SEVENTH = known("maj7");

const chordOn = (root: PitchClass, quality: Quality): Chord => ({ root: pitchClassOf(root), quality, bass: null });
const has = (chord: Chord, interval: number) => chord.quality.intervals.includes(interval);

export const isDominantSeventh = (chord: Chord): boolean => has(chord, MAJOR_THIRD) && has(chord, MINOR_SEVENTH);

const bassUnder = (root: PitchClass, bass: PitchClass | null) => (bass === null || bass === root ? null : bass);

export function tritoneSub(chord: Chord): Rewrite {
  if (!isDominantSeventh(chord)) return { leftAlone: "not a dominant seventh, so it has no tritone substitute" };
  const root = pitchClassOf(chord.root + TRITONE);
  return { chord: { root, quality: chord.quality, bass: bassUnder(root, chord.bass === null ? null : pitchClassOf(chord.bass + TRITONE)) } };
}

const axisSum = (tonic: PitchClass) => 2 * tonic + MINOR_THIRD + MAJOR_THIRD;

export const mirrored = (tonic: PitchClass) => (pitchClass: PitchClass): PitchClass => pitchClassOf(axisSum(tonic) - pitchClass);

export const negativeHarmony = (tonic: PitchClass) => (chord: Chord): Rewrite => {
  const mirror = mirrored(tonic);
  const tones = toneClassesOf(chord).map(mirror);
  const found = chordWithRootIn(tones, rootsFrom(mirror(chord.root + FIFTH), tones));
  if (!found) return { leftAlone: "SAW can't name its mirror as a chord" };
  return { chord: { ...found, bass: bassUnder(found.root, chord.bass === null ? null : mirror(chord.bass)) } };
};

const SAME_NOTES_FROM_ITS_THIRD: Readonly<Record<string, Quality>> = { m7: SIXTH, m7b5: MINOR_SIXTH };
const MINOR_SIXTH_FROM = new Set(["m", "m6", "mmaj7", "m9", "madd9"]);

export function sixthOf(chord: Chord): Rewrite {
  const fromThird = SAME_NOTES_FROM_ITS_THIRD[chord.quality.suffix];
  if (fromThird) return { chord: chordOn(chord.root + MINOR_THIRD, fromThird) };
  if (MINOR_SIXTH_FROM.has(chord.quality.suffix)) return { chord: chordOn(chord.root, MINOR_SIXTH) };
  if (chord.quality.family === "major" && has(chord, MAJOR_THIRD) && has(chord, FIFTH)) return { chord: chordOn(chord.root, SIXTH) };
  return { leftAlone: "Barry Harris's sixth chords cover major and minor chords; dominants and others stay as they are" };
}

export const diminishedUnder = (sixth: Chord): Chord => chordOn(sixth.root - HALF_STEP, DIMINISHED_SEVENTH);

export interface Key {
  tonic: PitchClass;
  minor: boolean;
}

export const sixthOfKey = (key: Key): Chord => chordOn(key.tonic, key.minor ? MINOR_SIXTH : SIXTH);

export type Harmonised = { pitches: Pitch[]; chord: Chord } | { leftAlone: string };

function closeBelow(melody: Pitch, tones: readonly PitchClass[]): Pitch[] {
  const below: Pitch[] = [];
  for (let pitch = melody - 1; below.length < VOICES_BELOW; pitch -= 1) if (tones.includes(pitchClassOf(pitch))) below.unshift(pitch);
  return [...below, melody];
}

export function barryHarrisUnder(melody: Pitch, key: Key): Harmonised {
  const sixth = sixthOfKey(key);
  const diminished = diminishedUnder(sixth);
  const chord = [sixth, diminished].find((each) => toneClassesOf(each).includes(pitchClassOf(melody)));
  if (!chord) return { leftAlone: `not in the ${chordName({ ...sixth, quality: known("") })}${key.minor ? " minor" : ""} sixth diminished scale` };
  return { pitches: closeBelow(melody, toneClassesOf(chord)), chord };
}

export interface TimedChord {
  startTick: number;
  durationTicks: number;
  chord: Chord | null;
}

export type Cycle = { replaced: readonly TimedChord[]; into: TimedChord[] } | { refused: string };

const isArrival = (chord: Chord | null) => chord !== null && chord.quality.family === "major" && has(chord, MAJOR_THIRD);

function cycleTo(home: PitchClass): Chord[] {
  const lower = home - MAJOR_THIRD;
  const upper = home + MAJOR_THIRD;
  return [
    chordOn(lower + FIFTH, DOMINANT_SEVENTH),
    chordOn(lower, MAJOR_SEVENTH),
    chordOn(upper + FIFTH, DOMINANT_SEVENTH),
    chordOn(upper, MAJOR_SEVENTH),
    chordOn(home + FIFTH, DOMINANT_SEVENTH),
  ];
}

const isTheTwo = (chord: Chord | null, home: PitchClass) => chord !== null && chord.quality.family === "minor" && chord.root === pitchClassOf(home + MAJOR_SECOND);

export function coltraneChanges(progression: readonly TimedChord[], ticksPerBeat: number): Cycle {
  const arrivalAt = progression.map((each) => isArrival(each.chord)).lastIndexOf(true);
  if (arrivalAt < 0) return { refused: "Coltrane changes need a major chord to arrive at in these bars" };
  if (arrivalAt === 0) return { refused: "Coltrane changes need chords before the major chord they arrive at" };
  const arrival = progression[arrivalAt];
  const home = arrival.chord!.root;
  const replaced = progression.slice(0, arrivalAt);
  const first = replaced[0];
  const chords = [...(isTheTwo(first.chord, home) ? [first.chord!] : []), ...cycleTo(home)];
  const beats = Math.floor((arrival.startTick - first.startTick) / ticksPerBeat);
  if (beats < chords.length) return { refused: `Coltrane changes need a beat for each of their ${chords.length} chords before the arrival; give more bars` };
  const startOf = (at: number) => (at === chords.length ? arrival.startTick : first.startTick + Math.floor((at * beats) / chords.length) * ticksPerBeat);
  return { replaced, into: chords.map((chord, at) => ({ startTick: startOf(at), durationTicks: startOf(at + 1) - startOf(at), chord })) };
}
