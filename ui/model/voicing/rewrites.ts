import { chordName, chordWithRootIn, qualityOf, rootName, rootsFrom, toneClassesOf, type Chord, type Quality } from "./chords";
import { pitchClassOf, type Pitch, type PitchClass } from "./pitches";

export type Rewrite = { chord: Chord } | { leftAlone: string };

export const MINOR_THIRD = 3;
export const MAJOR_THIRD = 4;
const TRITONE = 6;
const FIFTH = 7;
const MAJOR_SECOND = 2;
const MINOR_SEVENTH = 10;
const MAJOR_SIXTH = 9;
const HALF_STEP = 1;
const VOICES_BELOW = 3;
const LOWEST_PITCH = 0;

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
const MINOR_SEVENTH_QUALITY = known("m7");

const chordOn = (root: PitchClass, quality: Quality): Chord => ({ root: pitchClassOf(root), quality, bass: null });
const has = (chord: Chord, interval: number) => chord.quality.intervals.includes(interval);

const isDominantSeventh = (chord: Chord): boolean => has(chord, MAJOR_THIRD) && has(chord, MINOR_SEVENTH);

const bassUnder = (root: PitchClass, bass: PitchClass | null) => (bass === null || bass === root ? null : bass);

export function tritoneSub(chord: Chord): Rewrite {
  if (!isDominantSeventh(chord)) return { leftAlone: "not a dominant seventh, so it has no tritone substitute" };
  const root = pitchClassOf(chord.root + TRITONE);
  return { chord: { root, quality: chord.quality, bass: bassUnder(root, chord.bass === null ? null : pitchClassOf(chord.bass + TRITONE)) } };
}

const axisSum = (tonic: PitchClass) => 2 * tonic + MINOR_THIRD + MAJOR_THIRD;

const mirrored = (tonic: PitchClass) => (pitchClass: PitchClass): PitchClass => pitchClassOf(axisSum(tonic) - pitchClass);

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

export const stepDownInto = (tones: readonly PitchClass[]) => (pitch: Pitch): Pitch => {
  let below = pitch - 1;
  while (!tones.includes(pitchClassOf(below))) below -= 1;
  return below;
};

function closeBelow(melody: Pitch, tones: readonly PitchClass[]): Pitch[] {
  const voices = [melody];
  while (voices.length <= VOICES_BELOW) voices.unshift(stepDownInto(tones)(voices[0]));
  return voices;
}

export function barryHarrisUnder(melody: Pitch, key: Key): Harmonised {
  const sixth = sixthOfKey(key);
  const diminished = diminishedUnder(sixth);
  const chord = [sixth, diminished].find((each) => toneClassesOf(each).includes(pitchClassOf(melody)));
  if (!chord) return { leftAlone: `not in the ${chordName({ ...sixth, quality: known("") })}${key.minor ? " minor" : ""} sixth diminished scale` };
  const pitches = closeBelow(melody, toneClassesOf(chord));
  if (pitches[0] < LOWEST_PITCH) return { leftAlone: "too low for three notes under it" };
  return { pitches, chord };
}

export interface TimedChord {
  startTick: number;
  durationTicks: number;
  chord: Chord | null;
}

export interface CycleChord extends TimedChord {
  chord: Chord;
}

export type Cycle = { replaced: readonly TimedChord[]; into: CycleChord[]; arrival: CycleChord } | { refused: string };

export interface Meter {
  ticksPerBeat: number;
  ticksPerBar: number;
}

const isArrival = (chord: Chord | null): chord is Chord => chord !== null && chord.quality.family === "major" && has(chord, MAJOR_THIRD);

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

const isTheTwo = (chord: Chord | null, home: PitchClass): chord is Chord => chord !== null && chord.quality.family === "minor" && chord.root === pitchClassOf(home + MAJOR_SECOND);

const LEAD_IN_REFUSED = "Coltrane changes lead into one major chord";

function arrivalIn(progression: readonly TimedChord[]): { at: number; arrival: CycleChord } | { refused: string } {
  const at = progression.map((each) => isArrival(each.chord)).lastIndexOf(true);
  const found = progression.at(at);
  if (at < 0 || !found || !isArrival(found.chord)) return { refused: `${LEAD_IN_REFUSED}, and these bars have no major chord to arrive at` };
  if (at === 0) return { refused: `${LEAD_IN_REFUSED}, and these bars have no chords before it` };
  const arrival = { ...found, chord: found.chord };
  const earlier = progression.slice(0, at).find((each) => isArrival(each.chord) && each.chord.root !== arrival.chord.root);
  if (earlier?.chord) return { refused: `${LEAD_IN_REFUSED}: these bars arrive at ${chordName(earlier.chord)} before ${chordName(arrival.chord)}; give bars that end on one arrival` };
  return { at, arrival };
}

function lastBarOf(arrival: CycleChord, meter: Meter): CycleChord {
  if (arrival.durationTicks <= meter.ticksPerBar) return arrival;
  const end = arrival.startTick + arrival.durationTicks;
  return { ...arrival, startTick: end - meter.ticksPerBar, durationTicks: meter.ticksPerBar };
}

export function coltraneChanges(progression: readonly TimedChord[], meter: Meter): Cycle {
  const found = arrivalIn(progression);
  if ("refused" in found) return found;
  const arrival = lastBarOf(found.arrival, meter);
  const held = arrival !== found.arrival;
  const home = arrival.chord.root;
  const replaced = progression.slice(0, held ? found.at + 1 : found.at);
  const first = replaced[0];
  const chords = [...(isTheTwo(first.chord, home) ? [first.chord] : []), ...cycleTo(home)];
  const beats = Math.floor((arrival.startTick - first.startTick) / meter.ticksPerBeat);
  if (beats < chords.length) return { refused: `Coltrane changes need a beat for each of their ${chords.length} chords before the arrival; give more bars` };
  const startOf = (at: number) => (at === chords.length ? arrival.startTick : first.startTick + Math.floor((at * beats) / chords.length) * meter.ticksPerBeat);
  const cycle = chords.map((chord, at) => ({ startTick: startOf(at), durationTicks: startOf(at + 1) - startOf(at), chord }));
  return { replaced, into: held ? [...cycle, arrival] : cycle, arrival };
}

export type LeadIn<T extends TimedChord> = { target: T; before: T; kept: Chord; dominant: Chord; splitTick: number } | { target: T; leftAlone: string };

const FEWEST_BEATS_TO_SHARE = 2;

const leadInto = (before: TimedChord, next: TimedChord, meter: Meter): { kept: Chord; dominant: Chord; splitTick: number } | { leftAlone: string } => {
  if (!before.chord || !next.chord) return { leftAlone: "SAW can't name it or the chord before it as a chord" };
  if (!has(next.chord, FIFTH)) return { leftAlone: "it has no perfect fifth, so no dominant of its own" };
  const fifth = pitchClassOf(next.chord.root + FIFTH);
  if (before.chord.root === fifth && isDominantSeventh(before.chord)) return { leftAlone: `already led in by its dominant, ${chordName(before.chord)}` };
  const beats = Math.floor(before.durationTicks / meter.ticksPerBeat);
  if (beats < FEWEST_BEATS_TO_SHARE) return { leftAlone: `the chord before it is under ${FEWEST_BEATS_TO_SHARE} beats, too short to share` };
  return { kept: before.chord, dominant: chordOn(fifth, DOMINANT_SEVENTH), splitTick: before.startTick + Math.floor(beats / 2) * meter.ticksPerBeat };
};

export function appliedDominants<T extends TimedChord>(progression: readonly T[], meter: Meter): LeadIn<T>[] {
  return progression.slice(1).map((target, at) => {
    const before = progression[at];
    const found = leadInto(before, target, meter);
    return "leftAlone" in found ? { target, ...found } : { target, before, ...found };
  });
}

export type Turnaround<T extends TimedChord> = { replaced: readonly T[]; into: CycleChord[]; arrival: CycleChord } | { refused: string } | { leftAlone: string; first: T };

const TURNAROUND_LENGTH = 4;

const turnaroundIn = (tonic: PitchClass): Chord[] => [
  chordOn(tonic + MAJOR_THIRD, MINOR_SEVENTH_QUALITY),
  chordOn(tonic + MAJOR_SIXTH, MINOR_SEVENTH_QUALITY),
  chordOn(tonic + MAJOR_SECOND, MINOR_SEVENTH_QUALITY),
  chordOn(tonic + FIFTH, DOMINANT_SEVENTH),
];

const sameChord = (one: Chord | null, other: Chord) => one !== null && chordName(one) === chordName(other);

export function gospelTurnaround<T extends TimedChord>(progression: readonly T[], key: Key): Turnaround<T> {
  if (key.minor) return { refused: "the gospel turnaround is iii–vi–ii–V in a major key; name a major key" };
  const tonic = rootName(key.tonic);
  const isTonic = (chord: Chord | null): chord is Chord => chord?.root === key.tonic;
  const at = progression.map((each) => isTonic(each.chord)).lastIndexOf(true);
  const found = progression.at(at);
  if (at < 0 || !found || !isTonic(found.chord)) return { refused: `these bars have no ${tonic} chord for the turnaround to arrive at` };
  if (at < TURNAROUND_LENGTH) return { refused: `the turnaround needs four chords before the last ${tonic} chord; give more bars` };
  const replaced = progression.slice(at - TURNAROUND_LENGTH, at);
  const chords = turnaroundIn(key.tonic);
  if (replaced.every((each, place) => sameChord(each.chord, chords[place]))) return { leftAlone: "already a iii–vi–ii–V into the last tonic chord", first: replaced[0] };
  const into = replaced.map((each, place) => ({ startTick: each.startTick, durationTicks: each.durationTicks, chord: chords[place] }));
  return { replaced, into, arrival: { ...found, chord: found.chord } };
}
