import type { Chord } from "./chords";
import { pitchClassOf, spreadOf, type Pitch, type PitchClass } from "./pitches";
import { DEFAULT_RANGES, voicingKey, voicingsOf, type Instrument, type Range, type Voicing } from "./voicings";

export interface Choices {
  instrument: Instrument;
  range: Range;
  fits: (voicing: Voicing) => boolean;
}

export const ANY_VOICING: Choices = { instrument: "any", range: DEFAULT_RANGES.any, fits: () => true };

export interface ChordToVoice {
  tones: readonly PitchClass[];
  bass: PitchClass | null;
}

const motionOf = (from: readonly Pitch[], to: readonly Pitch[]) => to.reduce((total, pitch, at) => total + Math.abs(pitch - from[at]), 0);

export const largestMove = (from: readonly Pitch[], to: readonly Pitch[]) => Math.max(...to.map((pitch, at) => Math.abs(pitch - from[at])));

const heldOf = (from: readonly Pitch[], to: readonly Pitch[]) => to.filter((pitch) => from.includes(pitch)).length;

export const STEP = 2;

const leapsOf = (from: readonly Pitch[], to: readonly Pitch[]) => (largestMove(from, to) > STEP ? 1 : 0);

const smoother = (from: readonly Pitch[]) => (one: Voicing, other: Voicing) =>
  leapsOf(from, one.pitches) - leapsOf(from, other.pitches) ||
  motionOf(from, one.pitches) - motionOf(from, other.pitches) ||
  largestMove(from, one.pitches) - largestMove(from, other.pitches) ||
  heldOf(from, other.pitches) - heldOf(from, one.pitches) ||
  voicingKey(one.pitches).localeCompare(voicingKey(other.pitches));

export function candidatesFor(chord: ChordToVoice, choices: Choices): Voicing[] {
  const all = voicingsOf(chord.tones, choices.instrument, choices.range, chord.bass);
  const fitting = all.filter(choices.fits);
  return fitting.length > 0 ? fitting : all;
}

export function nextVoicing(from: readonly Pitch[], chord: ChordToVoice, choices: Choices): Voicing | null {
  return [...candidatesFor(chord, choices)].sort(smoother(from))[0] ?? null;
}

const middleOf = (range: Range) => (range.lowest + range.highest) / 2;
const centreOf = (pitches: readonly Pitch[]) => pitches.reduce((total, pitch) => total + pitch, 0) / pitches.length;
const SPREAD_WEIGHT = 0.5;
const awayFrom = (middle: number) => (pitches: readonly Pitch[]) => Math.abs(centreOf(pitches) - middle) + SPREAD_WEIGHT * spreadOf(pitches);

export function firstVoicing(chord: ChordToVoice, choices: Choices, current: readonly Pitch[] | null): Voicing | null {
  const candidates = candidatesFor(chord, choices);
  const kept = current && candidates.find((candidate) => voicingKey(candidate.pitches) === voicingKey(current));
  if (kept && choices.fits(kept)) return kept;
  const away = awayFrom(middleOf(choices.range));
  return (
    [...candidates].sort(
      (one, other) =>
        away(one.pitches) - away(other.pitches) ||
        voicingKey(one.pitches).localeCompare(voicingKey(other.pitches)),
    )[0] ?? null
  );
}

const LINE_STEPS = 4;
const INNER_VOICES = [1, 2];
const TRIAD_FAMILIES = new Set(["", "m"]);

export function movingLine(pitches: readonly Pitch[], chord: Chord): Pitch[][] {
  if (!TRIAD_FAMILIES.has(chord.quality.suffix) || chord.bass !== null) return [[...pitches]];
  const rootsAt = pitches.flatMap((pitch, at) => (pitchClassOf(pitch) === chord.root ? [at] : []));
  const doubled = rootsAt.length > 1 ? (INNER_VOICES.find((at) => rootsAt.includes(at)) ?? null) : null;
  if (doubled === null) return [[...pitches]];
  const steps: Pitch[][] = [];
  for (let step = 0; step < LINE_STEPS; step++) {
    const moved = pitches[doubled] - step;
    if (moved <= pitches[doubled - 1]) break;
    steps.push(pitches.map((pitch, at) => (at === doubled ? moved : pitch)));
  }
  return steps;
}

export const voicingAfter = (previous: readonly Pitch[] | null, chord: ChordToVoice, choices: Choices): Voicing | null =>
  previous ? nextVoicing(previous, chord, choices) : firstVoicing(chord, choices, null);

export function voicingsInTurn(chords: readonly ChordToVoice[], before: readonly Pitch[] | null, choices: Choices): Pitch[][] | null {
  const voiced: Pitch[][] = [];
  for (const chord of chords) {
    const voicing = voicingAfter(voiced.at(-1) ?? before, chord, choices);
    if (!voicing) return null;
    voiced.push(voicing.pitches);
  }
  return voiced;
}
