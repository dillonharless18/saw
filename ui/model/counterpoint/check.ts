import type { NoteView } from "../../bridge";
import { NOTE_NAMES, pitchName } from "../../pianoRoll/noteText";
import { barOf, beatOf, type Meter } from "../lyricStress";
import { RULE_IDS, type RuleId, type Rules, type Scope } from "./rules";
import type { Voice, VoiceNote } from "./voices";

export interface VoiceLeadingFinding {
  rule: RuleId;
  tick: number;
  bar: number;
  beat: number;
  voices: string[];
  notes: NoteView[];
  what: string;
}

export interface VoiceLeadingInput {
  voices: readonly Voice[];
  meter: Meter;
  keyRoot: number | null;
  rules: Rules;
}

interface Found {
  rule: RuleId;
  tick: number;
  voices: readonly Voice[];
  notes: readonly NoteView[];
  what: string;
}

interface Pair {
  upper: Voice;
  lower: Voice;
}

interface Motion {
  from: NoteView;
  to: NoteView;
}

const OCTAVE = 12;
const FIFTH = 7;
const UNISON = 0;
const STEP = 2;
const HALF_STEP = 1;

export const SINGER_RANGES = [
  { name: "soprano", lowest: 60, highest: 79 },
  { name: "alto", lowest: 55, highest: 74 },
  { name: "tenor", lowest: 48, highest: 67 },
  { name: "bass", lowest: 40, highest: 60 },
] as const;

export const rangesApply = (voices: readonly Voice[]) => voices.length === SINGER_RANGES.length;

const soundingAt = (voice: Voice, tick: number): NoteView | null =>
  voice.notes.find(({ note, endTick }) => note.startTick <= tick && tick < endTick)?.note ?? null;

const momentsOf = (voices: readonly Voice[]): number[] => [...new Set(voices.flatMap((voice) => voice.notes.map(({ note }) => note.startTick)))].sort((a, b) => a - b);

const intervalClass = (upper: NoteView, lower: NoteView) => Math.abs(upper.pitch - lower.pitch) % OCTAVE;

const movedBy = ({ from, to }: Motion) => (from === to ? 0 : to.pitch - from.pitch);

const similar = (upper: Motion, lower: Motion) => movedBy(upper) !== 0 && movedBy(lower) !== 0 && Math.sign(movedBy(upper)) === Math.sign(movedBy(lower));

const motionOver = (voice: Voice, from: number, to: number): Motion | null => {
  const [was, now] = [soundingAt(voice, from), soundingAt(voice, to)];
  return was && now ? { from: was, to: now } : null;
};

const motionText = (upper: Motion, lower: Motion) => `${pitchName(upper.from.pitch)}→${pitchName(upper.to.pitch)} over ${pitchName(lower.from.pitch)}→${pitchName(lower.to.pitch)}`;

function pairsIn(voices: readonly Voice[], scope: Scope, adjacentOnly: boolean): Pair[] {
  if (voices.length < 2) return [];
  if (scope === "outer") return [{ upper: voices[0], lower: voices[voices.length - 1] }];
  if (adjacentOnly) return voices.slice(1).map((lower, at) => ({ upper: voices[at], lower }));
  return voices.flatMap((upper, at) => voices.slice(at + 1).map((lower) => ({ upper, lower })));
}

const voicesIn = (voices: readonly Voice[], scope: Scope): Voice[] => (scope === "outer" && voices.length > 1 ? [voices[0], voices[voices.length - 1]] : [...voices]);

type MotionRule = (upper: Motion, lower: Motion) => boolean;

const parallelInto = (interval: number): MotionRule => (upper, lower) =>
  similar(upper, lower) && intervalClass(upper.from, lower.from) === interval && intervalClass(upper.to, lower.to) === interval;

const hiddenInto = (interval: number): MotionRule => (upper, lower) =>
  similar(upper, lower) && intervalClass(upper.from, lower.from) !== interval && intervalClass(upper.to, lower.to) === interval && Math.abs(movedBy(upper)) > STEP;

const MOTION_RULES: Partial<Record<RuleId, MotionRule>> = {
  parallel_fifths: parallelInto(FIFTH),
  parallel_octaves: parallelInto(UNISON),
  hidden_fifths: hiddenInto(FIFTH),
  hidden_octaves: hiddenInto(UNISON),
};

function motionFindings(rule: RuleId, holds: MotionRule, pairs: readonly Pair[], moments: readonly number[]): Found[] {
  return pairs.flatMap(({ upper, lower }) =>
    moments.slice(1).flatMap((tick, at) => {
      const [up, down] = [motionOver(upper, moments[at], tick), motionOver(lower, moments[at], tick)];
      if (!up || !down || !holds(up, down)) return [];
      return [{ rule, tick, voices: [upper, lower], notes: [up.to, down.to], what: motionText(up, down) }];
    }),
  );
}

const crossedAt = ({ upper, lower }: Pair, tick: number) => {
  const [high, low] = [soundingAt(upper, tick), soundingAt(lower, tick)];
  return high && low && high.pitch < low.pitch ? { high, low } : null;
};

function crossings(pairs: readonly Pair[], moments: readonly number[]): Found[] {
  return pairs.flatMap((pair) =>
    moments.flatMap((tick, at) => {
      const crossed = crossedAt(pair, tick);
      if (!crossed || (at > 0 && crossedAt(pair, moments[at - 1]))) return [];
      const what = `${pitchName(crossed.high.pitch)} is below ${pitchName(crossed.low.pitch)}`;
      return [{ rule: "voice_crossing" as const, tick, voices: [pair.upper, pair.lower], notes: [crossed.high, crossed.low], what }];
    }),
  );
}

function overlapAt(pair: Pair, from: number, to: number): Found | null {
  const [up, down] = [motionOver(pair.upper, from, to), motionOver(pair.lower, from, to)];
  if (!up || !down || crossedAt(pair, to)) return null;
  const past = (mover: Voice, moved: Motion, other: Voice, held: NoteView): Found => ({
    rule: "voice_overlap",
    tick: to,
    voices: [pair.upper, pair.lower],
    notes: [moved.to],
    what: `${mover.name} moves to ${pitchName(moved.to.pitch)}, past the ${pitchName(held.pitch)} ${other.name} held just before`,
  });
  if (movedBy(down) !== 0 && down.to.pitch > up.from.pitch) return past(pair.lower, down, pair.upper, up.from);
  if (movedBy(up) !== 0 && up.to.pitch < down.from.pitch) return past(pair.upper, up, pair.lower, down.from);
  return null;
}

const overlaps = (pairs: readonly Pair[], moments: readonly number[]): Found[] =>
  pairs.flatMap((pair) => moments.slice(1).flatMap((tick, at) => overlapAt(pair, moments[at], tick) ?? []));

const lineOf = (voice: Voice): NoteView[] => voice.notes.map(({ note }: VoiceNote) => note);

const stepsOf = (voice: Voice) => {
  const line = lineOf(voice);
  return line.slice(1).map((to, at) => ({ from: line[at], to, next: line[at + 2] as NoteView | undefined }));
};

const wideLeaps = (voice: Voice): Found[] =>
  stepsOf(voice).flatMap(({ from, to }) => {
    const leap = Math.abs(to.pitch - from.pitch);
    return leap > OCTAVE ? [{ rule: "leap_over_octave" as const, tick: to.startTick, voices: [voice], notes: [from, to], what: `${pitchName(from.pitch)}→${pitchName(to.pitch)}, ${leap} semitones` }] : [];
  });

const steppedBack = (leap: number, back: number) => Math.sign(back) === -Math.sign(leap) && Math.abs(back) <= STEP;

const leapsNotRecovered = (voice: Voice, recoverFrom: number): Found[] =>
  stepsOf(voice).flatMap(({ from, to, next }) => {
    const leap = to.pitch - from.pitch;
    if (Math.abs(leap) < recoverFrom || !next || steppedBack(leap, next.pitch - to.pitch)) return [];
    return [{ rule: "leap_not_recovered" as const, tick: to.startTick, voices: [voice], notes: [from, to, next], what: `${pitchName(from.pitch)}→${pitchName(to.pitch)}, then ${pitchName(next.pitch)}` }];
  });

function leadingTones(voice: Voice, keyRoot: number): Found[] {
  const leadingTone = (keyRoot + OCTAVE - HALF_STEP) % OCTAVE;
  return stepsOf(voice).flatMap(({ from, to }) => {
    if (from.pitch % OCTAVE !== leadingTone || to.pitch === from.pitch || to.pitch - from.pitch === HALF_STEP) return [];
    return [{ rule: "leading_tone" as const, tick: from.startTick, voices: [voice], notes: [from, to], what: `${pitchName(from.pitch)}→${pitchName(to.pitch)}; the tonic is ${NOTE_NAMES[keyRoot]}` }];
  });
}

function outOfRange(voices: readonly Voice[], scoped: readonly Voice[]): Found[] {
  if (!rangesApply(voices)) return [];
  return scoped.flatMap((voice) => {
    const range = SINGER_RANGES[voices.indexOf(voice)];
    const outside = lineOf(voice).filter(({ pitch }) => pitch < range.lowest || pitch > range.highest);
    if (outside.length === 0) return [];
    const pitches = outside.map(({ pitch }) => pitch);
    const what = `${pitchName(Math.min(...pitches))} to ${pitchName(Math.max(...pitches))}, ${outside.length} note${outside.length === 1 ? "" : "s"}; ${range.name} range ${pitchName(range.lowest)} to ${pitchName(range.highest)}`;
    return [{ rule: "out_of_range" as const, tick: outside[0].startTick, voices: [voice], notes: outside, what }];
  });
}

function foundBy(rule: RuleId, scope: Scope, { voices, keyRoot, rules }: VoiceLeadingInput, moments: readonly number[]): Found[] {
  const motionRule = MOTION_RULES[rule];
  if (motionRule) return motionFindings(rule, motionRule, pairsIn(voices, scope, false), moments);
  if (rule === "voice_crossing") return crossings(pairsIn(voices, scope, true), moments);
  if (rule === "voice_overlap") return overlaps(pairsIn(voices, scope, true), moments);
  const scoped = voicesIn(voices, scope);
  if (rule === "leap_over_octave") return scoped.flatMap(wideLeaps);
  if (rule === "leap_not_recovered") return scoped.flatMap((voice) => leapsNotRecovered(voice, rules.recoverLeapsFrom));
  if (rule === "leading_tone") return keyRoot === null ? [] : scoped.flatMap((voice) => leadingTones(voice, keyRoot));
  return outOfRange(voices, scoped);
}

export function voiceLeadingCheck(input: VoiceLeadingInput): VoiceLeadingFinding[] {
  const moments = momentsOf(input.voices);
  return RULE_IDS.flatMap((rule) => {
    const scope = input.rules.scopes[rule];
    return scope ? foundBy(rule, scope, input, moments) : [];
  })
    .sort((a, b) => a.tick - b.tick || RULE_IDS.indexOf(a.rule) - RULE_IDS.indexOf(b.rule))
    .map(({ rule, tick, voices, notes, what }) => ({ rule, tick, bar: barOf(tick, input.meter), beat: beatOf(tick, input.meter), voices: voices.map(({ name }) => name), notes: [...notes], what }));
}
