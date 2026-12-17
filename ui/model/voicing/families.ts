import { chordName, qualityOf, type Chord, type Quality } from "./chords";
import { pitchClassOf } from "./pitches";

export interface Substitution {
  chord: Chord;
  why: string;
}

interface Rule {
  from: readonly string[];
  to: (chord: Chord) => readonly { root: number; suffix: string }[];
  why: string;
}

const MINOR_THIRD = 3;
const HALF_STEP = 1;
const FLAT_FIFTH = 6;

const sameRoot = (suffixes: readonly string[]) => (chord: Chord) => suffixes.filter((suffix) => suffix !== chord.quality.suffix).map((suffix) => ({ root: chord.root, suffix }));
const moved = (by: number, suffix: string) => (chord: Chord) => [{ root: pitchClassOf(chord.root + by), suffix }];

const MAJOR_PARENTS = ["", "6", "maj7", "add9", "6/9", "maj9"];
const MINOR_PARENTS = ["m", "m7", "m9", "madd9"];
const PLAIN_DOMINANTS = ["7", "9", "13"];

const RULES: readonly Rule[] = [
  {
    from: MAJOR_PARENTS,
    to: sameRoot(["maj7", "6", "6/9", "add9"]),
    why: "same major family: a richer major chord on the same root can stand in, as long as the chord isn't acting as a dominant",
  },
  {
    from: MINOR_PARENTS,
    to: sameRoot(["m7", "m9"]),
    why: "same minor family: a minor 7 type on the same root can stand in for a minor chord",
  },
  {
    from: MINOR_PARENTS,
    to: sameRoot(["m6"]),
    why: "a minor 6 stands in for a minor chord that is acting as home (i) or as iv",
  },
  {
    from: PLAIN_DOMINANTS,
    to: sameRoot(["9", "13", "7sus4"]),
    why: "same dominant family: a 9th, 13th or suspended 7th on the same root keeps the dominant's pull",
  },
  {
    from: PLAIN_DOMINANTS,
    to: (chord) => [{ root: pitchClassOf(chord.root + FLAT_FIFTH), suffix: chord.quality.suffix }],
    why: "a dominant a flat fifth away shares its 3rd and 7th: the tritone substitute",
  },
  {
    from: ["7"],
    to: sameRoot(["7#5", "7b5"]),
    why: "an augmented or flat-five dominant sharpens the pull when the chord leads to its home chord (acts as V)",
  },
  {
    from: ["7"],
    to: moved(HALF_STEP, "m6"),
    why: "a minor 6 a half step above gives the dominant an altered sound",
  },
  {
    from: ["m6"],
    to: moved(-MINOR_THIRD, "m7b5"),
    why: "the half-diminished chord a minor third below has the same notes, heard from another root",
  },
  {
    from: ["m7b5"],
    to: moved(MINOR_THIRD, "m6"),
    why: "the minor 6 a minor third above has the same notes, heard from another root",
  },
];

const asChord = (root: number, quality: Quality): Chord => ({ root, quality, bass: null });

export function substitutionsFor(chord: Chord): Substitution[] {
  return RULES.filter((rule) => rule.from.includes(chord.quality.suffix)).flatMap((rule) =>
    rule.to(chord).flatMap(({ root, suffix }) => {
      const quality = qualityOf(suffix);
      return quality ? [{ chord: asChord(root, quality), why: rule.why }] : [];
    }),
  );
}

export function substitutionsText(substitutions: readonly Substitution[]): string {
  const byWhy = new Map<string, string[]>();
  for (const { chord, why } of substitutions) byWhy.set(why, [...(byWhy.get(why) ?? []), chordName(chord)]);
  return [...byWhy.entries()].map(([why, names]) => `${names.join(", ")} (${why})`).join("; ");
}
