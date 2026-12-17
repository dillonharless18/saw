import { isDoubled, OCTAVE, pitchClassOf, spreadOf, type Pitch, type PitchClass } from "./pitches";
import { voicingGroupOf, type VoicingGroup } from "./vSystem";

export const INSTRUMENTS = ["any", "keyboard", "guitar"] as const;
export type Instrument = (typeof INSTRUMENTS)[number];

export interface Range {
  lowest: Pitch;
  highest: Pitch;
}

export const MUTED = -1;
export type Fret = number;

export interface Voicing {
  pitches: Pitch[];
  group: VoicingGroup | null;
  frets: Fret[] | null;
}

export const STANDARD_TUNING: readonly Pitch[] = [40, 45, 50, 55, 59, 64];
export const HIGHEST_FRET = 15;
export const WIDEST_FRET_SPAN = 4;
export const HAND_SPAN = OCTAVE;

const C3 = 48;
const C6 = 84;
const THREE_OCTAVES_FROM_C3: Range = { lowest: C3, highest: C6 };

export const DEFAULT_RANGES: Readonly<Record<Instrument, Range>> = {
  any: THREE_OCTAVES_FROM_C3,
  keyboard: THREE_OCTAVES_FROM_C3,
  guitar: { lowest: STANDARD_TUNING[0], highest: STANDARD_TUNING[STANDARD_TUNING.length - 1] + HIGHEST_FRET },
};

const pitchesWithClass = (pitchClass: PitchClass, range: Range): Pitch[] => {
  const pitches: Pitch[] = [];
  for (let pitch = range.lowest; pitch <= range.highest; pitch++) if (pitchClassOf(pitch) === pitchClass) pitches.push(pitch);
  return pitches;
};

function everyPlacing(tones: readonly PitchClass[], range: Range): Pitch[][] {
  return tones.reduce<Pitch[][]>(
    (placed, tone) => placed.flatMap((partial) => pitchesWithClass(tone, range).map((pitch) => [...partial, pitch])),
    [[]],
  );
}

const isRising = (pitches: readonly Pitch[]) => pitches.every((pitch, at) => at === 0 || pitch > pitches[at - 1]);

const neighboursWithinAnOctave = (pitches: readonly Pitch[]) => pitches.every((pitch, at) => at === 0 || pitch - pitches[at - 1] <= OCTAVE);

const keepsTogether = (pitches: readonly Pitch[], group: VoicingGroup | null) => (isDoubled(pitches) ? neighboursWithinAnOctave(pitches) : group !== null);

export function twoHandsReach(pitches: readonly Pitch[]): boolean {
  return pitches.some((_, split) => split > 0 && spreadOf(pitches.slice(0, split)) <= HAND_SPAN && spreadOf(pitches.slice(split)) <= HAND_SPAN);
}

function stringSets(count: number, strings: number, from = 0): number[][] {
  if (count === 0) return [[]];
  const sets: number[][] = [];
  for (let string = from; string <= strings - count; string++) {
    for (const rest of stringSets(count - 1, strings, string + 1)) sets.push([string, ...rest]);
  }
  return sets;
}

const fretSpan = (frets: readonly Fret[]) => {
  const fretted = frets.filter((fret) => fret > 0);
  return fretted.length === 0 ? 0 : Math.max(...fretted) - Math.min(...fretted);
};

export function guitarFrets(pitches: readonly Pitch[]): Fret[] | null {
  const fingerings = stringSets(pitches.length, STANDARD_TUNING.length)
    .map((strings) => ({ strings, frets: strings.map((string, at) => pitches[at] - STANDARD_TUNING[string]) }))
    .filter(({ frets }) => frets.every((fret) => fret >= 0 && fret <= HIGHEST_FRET) && fretSpan(frets) <= WIDEST_FRET_SPAN)
    .sort((one, other) => fretSpan(one.frets) - fretSpan(other.frets) || Math.max(...one.frets) - Math.max(...other.frets));
  const best = fingerings[0];
  if (!best) return null;
  return STANDARD_TUNING.map((_, string) => {
    const at = best.strings.indexOf(string);
    return at < 0 ? MUTED : best.frets[at];
  });
}

export const voicingKey = (pitches: readonly Pitch[]) => pitches.join(" ");

function asVoicing(pitches: Pitch[], instrument: Instrument): Voicing | null {
  const group = voicingGroupOf(pitches);
  if (!keepsTogether(pitches, group)) return null;
  if (instrument === "keyboard" && !twoHandsReach(pitches)) return null;
  const frets = instrument === "guitar" ? guitarFrets(pitches) : null;
  if (instrument === "guitar" && frets === null) return null;
  return { pitches, group, frets };
}

export function voicingsOf(tones: readonly PitchClass[], instrument: Instrument, range: Range, bass: PitchClass | null = null): Voicing[] {
  const seen = new Set<string>();
  const voicings: Voicing[] = [];
  for (const placing of everyPlacing(tones, range)) {
    const pitches = [...placing].sort((one, other) => one - other);
    const key = voicingKey(pitches);
    if (seen.has(key) || !isRising(pitches) || (bass !== null && pitchClassOf(pitches[0]) !== bass)) continue;
    seen.add(key);
    const voicing = asVoicing(pitches, instrument);
    if (voicing) voicings.push(voicing);
  }
  return voicings.sort((one, other) => one.pitches[0] - other.pitches[0] || voicingKey(one.pitches).localeCompare(voicingKey(other.pitches)));
}

export const fretsText = (frets: readonly Fret[]) => frets.map((fret) => (fret === MUTED ? "x" : String(fret))).join("-");
