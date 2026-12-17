import type { NoteView } from "../../bridge";
import { NOTE_NAMES, pitchName } from "../../pianoRoll/noteText";
import { barOf, beatOf, type Meter } from "../lyricStress";
import { OCTAVE, pitchClassOf } from "../voicing/pitches";
import { STEP } from "../voicing/voiceLead";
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
  moments: number[];
  rest: number;
}

interface Motion {
  from: NoteView;
  to: NoteView;
}

const FIFTH = 7;
const UNISON = 0;
const HALF_STEP = 1;

export const SINGER_RANGES = [
  { name: "soprano", lowest: 60, highest: 79 },
  { name: "alto", lowest: 55, highest: 74 },
  { name: "tenor", lowest: 48, highest: 67 },
  { name: "bass", lowest: 40, highest: 60 },
] as const;

export const rangesApply = (voices: readonly Voice[]) => voices.length === SINGER_RANGES.length;

const heardAt = (voice: Voice, tick: number, rest: number): NoteView | null =>
  voice.notes.filter(({ note, endTick }) => note.startTick <= tick && tick - rest <= endTick).at(-1)?.note ?? null;

const momentsOf = (voices: readonly Voice[]): number[] => [...new Set(voices.flatMap((voice) => voice.notes.map(({ note }) => note.startTick)))].sort((a, b) => a - b);

const intervalClass = (upper: NoteView, lower: NoteView) => pitchClassOf(Math.abs(upper.pitch - lower.pitch));

const movedBy = ({ from, to }: Motion) => (from === to ? 0 : to.pitch - from.pitch);

const similar = (upper: Motion, lower: Motion) => movedBy(upper) !== 0 && movedBy(lower) !== 0 && Math.sign(movedBy(upper)) === Math.sign(movedBy(lower));

const motionOver = (voice: Voice, from: number, to: number, rest: number): Motion | null => {
  const [was, now] = [heardAt(voice, from, rest), heardAt(voice, to, rest)];
  return was && now ? { from: was, to: now } : null;
};

const motionText = (upper: Motion, lower: Motion) => `${pitchName(upper.from.pitch)}→${pitchName(upper.to.pitch)} over ${pitchName(lower.from.pitch)}→${pitchName(lower.to.pitch)}`;

const pairOf = (upper: Voice, lower: Voice, rest: number): Pair => ({ upper, lower, moments: momentsOf([upper, lower]), rest });

function pairsIn(voices: readonly Voice[], scope: Scope, adjacentOnly: boolean, rest: number): Pair[] {
  if (voices.length < 2) return [];
  if (scope === "outer") return [pairOf(voices[0], voices[voices.length - 1], rest)];
  if (adjacentOnly) return voices.slice(1).map((lower, at) => pairOf(voices[at], lower, rest));
  return voices.flatMap((upper, at) => voices.slice(at + 1).map((lower) => pairOf(upper, lower, rest)));
}

const voicesIn = (voices: readonly Voice[], scope: Scope): Voice[] => (scope === "outer" && voices.length > 1 ? [voices[0], voices[voices.length - 1]] : [...voices]);

type MotionRule = (upper: Motion, lower: Motion) => boolean;

const parallelInto = (interval: number): MotionRule => (upper, lower) =>
  similar(upper, lower) && intervalClass(upper.from, lower.from) === interval && intervalClass(upper.to, lower.to) === interval;

const hiddenInto = (interval: number): MotionRule => (upper, lower) =>
  similar(upper, lower) && intervalClass(upper.from, lower.from) !== interval && intervalClass(upper.to, lower.to) === interval && Math.abs(movedBy(upper)) > STEP;


function motionFindings(rule: RuleId, holds: MotionRule, pairs: readonly Pair[]): Found[] {
  return pairs.flatMap(({ upper, lower, moments, rest }) =>
    moments.slice(1).flatMap((tick, at) => {
      const [up, down] = [motionOver(upper, moments[at], tick, rest), motionOver(lower, moments[at], tick, rest)];
      if (!up || !down || !holds(up, down)) return [];
      return [{ rule, tick, voices: [upper, lower], notes: [up.to, down.to], what: motionText(up, down) }];
    }),
  );
}

const crossedAt = ({ upper, lower, rest }: Pair, tick: number) => {
  const [high, low] = [heardAt(upper, tick, rest), heardAt(lower, tick, rest)];
  return high && low && high.pitch < low.pitch ? { high, low } : null;
};

function crossings(pairs: readonly Pair[]): Found[] {
  return pairs.flatMap((pair) =>
    pair.moments.flatMap((tick, at) => {
      const crossed = crossedAt(pair, tick);
      if (!crossed || (at > 0 && crossedAt(pair, pair.moments[at - 1]))) return [];
      const what = `${pitchName(crossed.high.pitch)} is below ${pitchName(crossed.low.pitch)}`;
      return [{ rule: "voice_crossing" as const, tick, voices: [pair.upper, pair.lower], notes: [crossed.high, crossed.low], what }];
    }),
  );
}

function overlapAt(pair: Pair, from: number, to: number): Found | null {
  const [up, down] = [motionOver(pair.upper, from, to, pair.rest), motionOver(pair.lower, from, to, pair.rest)];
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

const overlaps = (pairs: readonly Pair[]): Found[] => pairs.flatMap((pair) => pair.moments.slice(1).flatMap((tick, at) => overlapAt(pair, pair.moments[at], tick) ?? []));

const lineOf = (voice: Voice): NoteView[] => voice.notes.map(({ note }: VoiceNote) => note);

interface Step {
  before: NoteView | undefined;
  from: NoteView;
  to: NoteView;
  next: NoteView | undefined;
}

const phrasesOf = (voice: Voice, rest: number): NoteView[][] =>
  voice.notes.reduce<NoteView[][]>((phrases, { note }, at) => {
    const restsBefore = at > 0 && note.startTick - voice.notes[at - 1].endTick > rest;
    if (at === 0 || restsBefore) return [...phrases, [note]];
    phrases[phrases.length - 1].push(note);
    return phrases;
  }, []);

const stepsOf = (voice: Voice, rest: number): Step[] =>
  phrasesOf(voice, rest).flatMap((phrase) => phrase.slice(1).map((to, at) => ({ before: phrase[at - 1], from: phrase[at], to, next: phrase[at + 2] })));

const wideLeaps = (voice: Voice, rest: number): Found[] =>
  stepsOf(voice, rest).flatMap(({ from, to }) => {
    const leap = Math.abs(to.pitch - from.pitch);
    return leap > OCTAVE ? [{ rule: "leap_over_octave" as const, tick: to.startTick, voices: [voice], notes: [from, to], what: `${pitchName(from.pitch)}→${pitchName(to.pitch)}, ${leap} semitones` }] : [];
  });

const steppedBack = (leap: number, back: number) => Math.sign(back) === -Math.sign(leap) && Math.abs(back) <= STEP;

const leapsNotRecovered = (voice: Voice, rest: number, recoverFrom: number): Found[] =>
  stepsOf(voice, rest).flatMap(({ from, to, next }) => {
    const leap = to.pitch - from.pitch;
    if (Math.abs(leap) < recoverFrom || !next || steppedBack(leap, next.pitch - to.pitch)) return [];
    return [{ rule: "leap_not_recovered" as const, tick: to.startTick, voices: [voice], notes: [from, to, next], what: `${pitchName(from.pitch)}→${pitchName(to.pitch)}, then ${pitchName(next.pitch)}` }];
  });

const passingDown = ({ before, from, to }: Step) => before?.pitch === from.pitch + HALF_STEP && to.pitch < from.pitch && from.pitch - to.pitch <= STEP;

const resolves = ({ from, to }: Step) => to.pitch === from.pitch || to.pitch - from.pitch === HALF_STEP;

function leadingTones(voice: Voice, rest: number, keyRoot: number): Found[] {
  const leadingTone = pitchClassOf(keyRoot - HALF_STEP);
  return stepsOf(voice, rest).flatMap((step) => {
    const { from, to } = step;
    if (pitchClassOf(from.pitch) !== leadingTone || resolves(step) || passingDown(step)) return [];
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

type RuleCheck = (input: VoiceLeadingInput, scope: Scope, rest: number) => Found[];

const byMotion = (rule: RuleId, holds: MotionRule): RuleCheck => ({ voices }, scope, rest) => motionFindings(rule, holds, pairsIn(voices, scope, false, rest));

const RULE_CHECKS: Readonly<Record<RuleId, RuleCheck>> = {
  parallel_fifths: byMotion("parallel_fifths", parallelInto(FIFTH)),
  parallel_octaves: byMotion("parallel_octaves", parallelInto(UNISON)),
  hidden_fifths: byMotion("hidden_fifths", hiddenInto(FIFTH)),
  hidden_octaves: byMotion("hidden_octaves", hiddenInto(UNISON)),
  voice_crossing: ({ voices }, scope, rest) => crossings(pairsIn(voices, scope, true, rest)),
  voice_overlap: ({ voices }, scope, rest) => overlaps(pairsIn(voices, scope, true, rest)),
  leap_over_octave: ({ voices }, scope, rest) => voicesIn(voices, scope).flatMap((voice) => wideLeaps(voice, rest)),
  leap_not_recovered: ({ voices, rules }, scope, rest) => voicesIn(voices, scope).flatMap((voice) => leapsNotRecovered(voice, rest, rules.recoverLeapsFrom)),
  leading_tone: ({ voices, keyRoot }, scope, rest) => (keyRoot === null ? [] : voicesIn(voices, scope).flatMap((voice) => leadingTones(voice, rest, keyRoot))),
  out_of_range: ({ voices }, scope) => outOfRange(voices, voicesIn(voices, scope)),
};

export function voiceLeadingCheck(input: VoiceLeadingInput): VoiceLeadingFinding[] {
  const longestRestInALine = input.meter.ticksPerBeat;
  return RULE_IDS.flatMap((rule) => {
    const scope = input.rules.scopes[rule];
    return scope ? RULE_CHECKS[rule](input, scope, longestRestInALine) : [];
  })
    .sort((a, b) => a.tick - b.tick || RULE_IDS.indexOf(a.rule) - RULE_IDS.indexOf(b.rule))
    .map(({ rule, tick, voices, notes, what }) => ({ rule, tick, bar: barOf(tick, input.meter), beat: beatOf(tick, input.meter), voices: voices.map(({ name }) => name), notes: [...notes], what }));
}
