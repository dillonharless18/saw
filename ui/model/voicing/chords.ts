import { letterClassOf, pitchClassOf, type PitchClass } from "./pitches";

export type Family = "major" | "minor" | "dominant";

export interface Quality {
  suffix: string;
  aliases: readonly string[];
  intervals: readonly number[];
  family: Family;
}

const quality = (suffix: string, intervals: readonly number[], family: Family, aliases: readonly string[] = []): Quality => ({ suffix, aliases, intervals, family });

export const QUALITIES: readonly Quality[] = [
  quality("", [0, 4, 7], "major", ["maj", "M"]),
  quality("m", [0, 3, 7], "minor", ["min", "-"]),
  quality("7", [0, 4, 7, 10], "dominant", ["dom7"]),
  quality("maj7", [0, 4, 7, 11], "major", ["M7", "ma7", "Δ7", "Δ"]),
  quality("m7", [0, 3, 7, 10], "minor", ["min7", "-7"]),
  quality("6", [0, 4, 7, 9], "major"),
  quality("m6", [0, 3, 7, 9], "minor", ["min6", "-6"]),
  quality("m7b5", [0, 3, 6, 10], "minor", ["ø", "ø7", "m7-5"]),
  quality("dim7", [0, 3, 6, 9], "dominant", ["°7", "o7"]),
  quality("mmaj7", [0, 3, 7, 11], "minor", ["m(maj7)", "mM7", "mΔ7", "-maj7"]),
  quality("add9", [0, 2, 4, 7], "major", ["/9"]),
  quality("madd9", [0, 2, 3, 7], "minor", ["m/9", "m(add9)"]),
  quality("6/9", [0, 2, 4, 7, 9], "major", ["69"]),
  quality("maj9", [0, 2, 4, 7, 11], "major", ["M9", "Δ9"]),
  quality("m9", [0, 2, 3, 7, 10], "minor", ["min9", "-9"]),
  quality("9", [0, 2, 4, 7, 10], "dominant"),
  quality("13", [0, 2, 4, 7, 9, 10], "dominant"),
  quality("7sus4", [0, 5, 7, 10], "dominant", ["7sus"]),
  quality("7b9", [0, 1, 4, 7, 10], "dominant"),
  quality("7#9", [0, 3, 4, 7, 10], "dominant"),
  quality("7#5", [0, 4, 8, 10], "dominant", ["7+", "aug7"]),
  quality("7b5", [0, 4, 6, 10], "dominant"),
  quality("sus4", [0, 5, 7], "major", ["sus"]),
  quality("sus2", [0, 2, 7], "major", ["2"]),
  quality("aug", [0, 4, 8], "dominant", ["+"]),
  quality("dim", [0, 3, 6], "minor", ["°", "o"]),
];

export interface Chord {
  root: PitchClass;
  quality: Quality;
  bass: PitchClass | null;
}

const ROOT_NAMES = ["C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
const SYMBOL = /^([A-G])(#|b|)([^/]*)(?:\/([A-G])(#|b|))?$/;
const FIFTH = 7;
const ROOT = 0;
const MOST_TONES = 4;

export const qualityOf = (suffix: string): Quality | undefined => QUALITIES.find((each) => each.suffix === suffix || each.aliases.includes(suffix));

export const toneClassesOf = (chord: Pick<Chord, "root" | "quality">): PitchClass[] => chord.quality.intervals.map((interval) => pitchClassOf(chord.root + interval));

const TRIAD_TONES = 3;

export const bassFits = (chord: Chord): boolean => chord.bass === null || toneClassesOf(chord).includes(chord.bass) || chord.quality.intervals.length <= TRIAD_TONES;

export const BASS_OF_ITS_OWN = "a bass of its own is allowed only under a three-note chord";

export type ChordRead = { chord: Chord } | { refused: string };

export function chordOf(symbol: string): ChordRead {
  const parts = SYMBOL.exec(symbol.trim());
  const found = parts && qualityOf(parts[3]);
  if (!parts || !found) return { refused: `"${symbol.trim()}" isn't a chord symbol SAW knows, such as Dm7, G7, Cmaj7, F#m7b5 or C/E.` };
  const root = letterClassOf(parts[1], parts[2]);
  const bass = parts[4] ? letterClassOf(parts[4], parts[5]) : null;
  const chord = { root, quality: found, bass };
  if (!bassFits(chord)) {
    return { refused: `in ${symbol.trim()} the bass note is not in the chord; ${BASS_OF_ITS_OWN}.` };
  }
  return { chord };
}

export const rootName = (pitchClass: PitchClass): string => ROOT_NAMES[pitchClass];

export const chordName = (chord: Chord): string =>
  `${rootName(chord.root)}${chord.quality.suffix}${chord.bass === null || chord.bass === chord.root ? "" : `/${rootName(chord.bass)}`}`;

function fourOf(intervals: readonly number[], keep: number | null): number[] {
  const leftOut = (dropped: number) => (each: number) => each !== dropped || each === keep;
  const withoutFifth = intervals.length > MOST_TONES ? intervals.filter(leftOut(FIFTH)) : [...intervals];
  return withoutFifth.length > MOST_TONES ? withoutFifth.filter(leftOut(ROOT)) : withoutFifth;
}

export function fourTones(chord: Chord): PitchClass[] {
  const keep = chord.bass === null ? null : pitchClassOf(chord.bass - chord.root);
  const kept = fourOf(chord.quality.intervals, keep);
  const tones = (kept.length > MOST_TONES ? fourOf(chord.quality.intervals, null) : kept).map((interval) => pitchClassOf(chord.root + interval));
  if (tones.length === MOST_TONES) return tones;
  const added = chord.bass !== null && !tones.includes(chord.bass) ? chord.bass : chord.root;
  return [added, ...tones];
}

const sameSet = (one: readonly PitchClass[], other: ReadonlySet<PitchClass>) => one.length === other.size && one.every((each) => other.has(each));

export function chordWithRootIn(pitchClasses: readonly PitchClass[], roots: readonly PitchClass[]): Pick<Chord, "root" | "quality"> | null {
  const heard = new Set(pitchClasses);
  for (const root of roots) {
    const found = QUALITIES.find((each) => sameSet(toneClassesOf({ root, quality: each }), heard));
    if (found) return { root, quality: found };
  }
  return null;
}

export const rootsFrom = (first: PitchClass, pitchClasses: readonly PitchClass[]): PitchClass[] => [
  first,
  ...[...new Set(pitchClasses)].filter((each) => each !== first).sort((one, other) => one - other),
];

export function chordNamed(pitchClasses: readonly PitchClass[], bass: PitchClass): Chord | null {
  const found = chordWithRootIn(pitchClasses, rootsFrom(bass, pitchClasses));
  return found && { ...found, bass: found.root === bass ? null : bass };
}
