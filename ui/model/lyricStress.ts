import type { NoteView, TrackId } from "../bridge";
import { asChecked, type Finding, type NoteAsChecked } from "./findings";
import { isYourMark, YOUR_MARK } from "./wordStress/overrides";
import { bareWordKey, isKnown, spelledAlike, withoutEndApostrophes, wordKey, type Stress, type StressAnswer, type Way, type WordStress } from "./wordStress/port";
import { isChosenWay, waysNumbered } from "./wordStress/ways";
import { answerAt, isYourMarkHere, type PlacesMarked } from "./wordStress/places";
import { splitOf, splitShown, type Splits } from "./wordStress/splits";
import { plural } from "./toldWords";

export const LYRIC_STRESS = "lyric stress";

export const HELD_ON = "-";

export interface Meter {
  ticksPerBeat: number;
  ticksPerBar: number;
  beatsPerBar: number;
}

export interface SungSyllable {
  text: string;
  notes: readonly NoteAsChecked[];
  startTick: number;
  heldTicks: number;
  shared: boolean;
}

export interface SungWord {
  key: string;
  syllables: readonly SungSyllable[];
}

export interface StressCheck {
  findings: Finding[];
  unknown: string[];
  notLinedUp: string[];
  splitNotSung: string[];
  yours: string[];
  here: WordHere[];
  chosen: WordSaid[];
  choices: ChoiceFound[];
  shared: number;
  words: number;
}

export interface WordHere {
  word: string;
  where: string;
}

export interface WordSaid {
  word: string;
  way: Way;
}

export interface ChoiceFound {
  word: string;
  ways: readonly Way[];
}

const isShared = (lyric: string) => lyric.trim().includes(" ");

const inTimeOrder = (notes: readonly NoteView[]) => [...notes].sort((a, b) => a.startTick - b.startTick || b.pitch - a.pitch);

function heldLonger(syllable: SungSyllable, note: NoteView): SungSyllable {
  const endTick = Math.max(syllable.startTick + syllable.heldTicks, note.startTick + note.durationTicks);
  return { ...syllable, notes: [...syllable.notes, asChecked(note)], heldTicks: endTick - syllable.startTick };
}

export function sungSyllables(notes: readonly NoteView[]): SungSyllable[] {
  return inTimeOrder(notes).reduce<SungSyllable[]>((sung, note) => {
    const lyric = note.lyric.trim();
    if (lyric === "") return sung;
    const last = sung.at(-1);
    if (lyric === HELD_ON) return last ? [...sung.slice(0, -1), heldLonger(last, note)] : sung;
    return [...sung, { text: lyric, notes: [asChecked(note)], startTick: note.startTick, heldTicks: note.durationTicks, shared: isShared(lyric) }];
  }, []);
}

export const startingIn = (syllables: readonly SungSyllable[], fromTick: number, toTick: number): SungSyllable[] =>
  syllables.filter((syllable) => syllable.startTick >= fromTick && syllable.startTick < toTick);

export const keysOfText = (text: string): string[] => text.split(/[\s\-–—]+/).map(wordKey).filter((key) => key !== "");

export type LinedUp = { words: SungWord[] } | { mismatch: string };

export const barBeatOf = (tick: number, meter: Meter) => `bar ${barOf(tick, meter)} beat ${beatOf(tick, meter)}`;

function sharedLinedUp(syllable: SungSyllable, keys: readonly string[], from: number): number | null {
  const sung = keysOfText(syllable.text);
  return sung.every((key, place) => from + place < keys.length && spelledAlike(keys[from + place], key)) ? from + sung.length : null;
}

interface Place {
  syllableAt: number;
  keyAt: number;
}

interface Step {
  word: SungWord;
  after: Place;
}

function syllablesSpelling(key: string, syllables: readonly SungSyllable[], from: number): SungSyllable[] | null {
  const spelled = withoutEndApostrophes(key);
  const run: SungSyllable[] = [];
  let heard = "";
  for (let at = from; heard !== spelled && at < syllables.length; at++) {
    const syllable = syllables[at];
    const longer = heard + bareWordKey(syllable.text);
    if (syllable.shared || !spelled.startsWith(longer)) break;
    heard = longer;
    run.push(syllable);
  }
  return heard === spelled ? run : null;
}

function sharedStep(syllable: SungSyllable, keys: readonly string[], { syllableAt, keyAt }: Place): Step | null {
  const after = sharedLinedUp(syllable, keys, keyAt);
  return after === null ? null : { word: { key: wordKey(syllable.text), syllables: [syllable] }, after: { syllableAt: syllableAt + 1, keyAt: after } };
}

function spelledStep(syllables: readonly SungSyllable[], keys: readonly string[], { syllableAt, keyAt }: Place): Step | null {
  const key = keys[keyAt];
  const run = syllablesSpelling(key, syllables, syllableAt);
  return run === null ? null : { word: { key, syllables: run }, after: { syllableAt: syllableAt + run.length, keyAt: keyAt + 1 } };
}

const stepFrom = (syllables: readonly SungSyllable[], keys: readonly string[], place: Place): Step | null =>
  syllables[place.syllableAt].shared ? sharedStep(syllables[place.syllableAt], keys, place) : spelledStep(syllables, keys, place);

type LinedUpFrom = { words: SungWord[]; after: Place } | { stuckAt: Place };

function linedUpFrom(syllables: readonly SungSyllable[], keys: readonly string[], from: Place): LinedUpFrom {
  const words: SungWord[] = [];
  let place = from;
  while (place.syllableAt < syllables.length && place.keyAt < keys.length) {
    const step = stepFrom(syllables, keys, place);
    if (!step) return { stuckAt: place };
    words.push(step.word);
    place = step.after;
  }
  return { words, after: place };
}

export function runsSpelling(syllables: readonly SungSyllable[], text: string): SungWord[][] {
  const keys = keysOfText(text);
  const runs: SungWord[][] = [];
  if (keys.length === 0) return runs;
  for (let syllableAt = 0; syllableAt < syllables.length; ) {
    const linedUp = linedUpFrom(syllables, keys, { syllableAt, keyAt: 0 });
    const spelled = "words" in linedUp && linedUp.after.keyAt === keys.length;
    if (spelled) runs.push(linedUp.words);
    syllableAt = spelled ? linedUp.after.syllableAt : syllableAt + 1;
  }
  return runs;
}

export function wordsLinedUp(syllables: readonly SungSyllable[], text: string, meter: Meter): LinedUp {
  const keys = keysOfText(text);
  const linedUp = linedUpFrom(syllables, keys, { syllableAt: 0, keyAt: 0 });
  if ("stuckAt" in linedUp) {
    const first = syllables[linedUp.stuckAt.syllableAt];
    return { mismatch: `the word "${keys[linedUp.stuckAt.keyAt]}" does not match the syllables sung from ${barBeatOf(first.startTick, meter)} ("${first.text}")` };
  }
  const left = syllables.at(linedUp.after.syllableAt);
  return left ? { mismatch: `the words ran out before the syllable "${left.text}" at ${barBeatOf(left.startTick, meter)}` } : { words: linedUp.words };
}

export const barOf = (tick: number, meter: Meter) => Math.floor(tick / meter.ticksPerBar) + 1;

export const beatOf = (tick: number, meter: Meter) => Math.round((1 + (tick % meter.ticksPerBar) / meter.ticksPerBeat) * 100) / 100;

export const BEAT_STRENGTH = { barStart: 3, midBar: 2, onTheBeat: 1, between: 0 } as const;

export function beatStrength(tick: number, meter: Meter): number {
  const inBar = tick % meter.ticksPerBar;
  if (inBar === 0) return BEAT_STRENGTH.barStart;
  if (meter.beatsPerBar % 2 === 0 && meter.beatsPerBar > 2 && inBar * 2 === meter.ticksPerBar) return BEAT_STRENGTH.midBar;
  return inBar % meter.ticksPerBeat === 0 ? BEAT_STRENGTH.onTheBeat : BEAT_STRENGTH.between;
}

const BEAT_WEIGHS = 2;
const HELD_A_BEAT = 1;
const HELD_TWO_BEATS = 2;

export function weightOf(syllable: SungSyllable, meter: Meter): number {
  const held = syllable.heldTicks / meter.ticksPerBeat;
  return BEAT_WEIGHS * beatStrength(syllable.startTick, meter) + (held >= HELD_A_BEAT ? 1 : 0) + (held >= HELD_TWO_BEATS ? 1 : 0);
}

const STRONG_BEAT = BEAT_STRENGTH.midBar;
const CLEARLY_HEAVIER = 2;

const beatsHeld = (syllable: SungSyllable, meter: Meter) => {
  const beats = Math.round((syllable.heldTicks / meter.ticksPerBeat) * 100) / 100;
  return plural(beats, "beat");
};

const strongBeatName = (tick: number, meter: Meter) => (tick % meter.ticksPerBar === 0 ? "the bar's first beat" : `beat ${beatOf(tick, meter)}, a strong beat`);

const shownAs = (syllables: readonly SungSyllable[], strong: number) =>
  syllables.map((syllable, place) => (place === strong ? syllable.text.toUpperCase() : syllable.text.toLowerCase())).join("-");

interface Found {
  word: SungWord;
  marked: readonly SungSyllable[];
  at: SungSyllable;
  what: string;
  why: string;
}

const findingOf = (trackId: TrackId, meter: Meter, { word, marked, at, what, why }: Found): Finding => ({
  checker: LYRIC_STRESS,
  trackId,
  notes: marked.flatMap((syllable) => syllable.notes),
  bar: barOf(at.startTick, meter),
  beat: beatOf(at.startTick, meter),
  about: word.key,
  what,
  why,
});

interface JudgedWord {
  word: SungWord;
  stresses: readonly Stress[];
}

interface SungStress {
  syllable: SungSyllable;
  stress: Stress | null;
  judged: JudgedWord | null;
}

function wrongSyllable({ word, stresses }: JudgedWord, meter: Meter): Found | null {
  const strong = stresses.indexOf("primary");
  if (strong < 0 || word.syllables.length < 2) return null;
  const weights = word.syllables.map((syllable) => weightOf(syllable, meter));
  const leaned = weights.reduce((most, weight, place) => (weight > weights[most] ? place : most), 0);
  if (stresses[leaned] !== "unstressed" || weights[leaned] - weights[strong] < CLEARLY_HEAVIER) return null;
  return {
    word,
    marked: word.syllables,
    at: word.syllables[leaned],
    what: `said ${shownAs(word.syllables, strong)}, sung ${shownAs(word.syllables, leaned)}`,
    why: "the music leans on a weak syllable and passes over the strong one",
  };
}

const isWeakHeldOnAStrongBeat = ({ syllable, stress }: SungStress, meter: Meter) =>
  stress === "unstressed" && beatStrength(syllable.startTick, meter) >= STRONG_BEAT && syllable.heldTicks >= meter.ticksPerBeat;

function outweighsItsStressedNeighbours(sung: readonly SungStress[], at: number, meter: Meter): boolean {
  const { syllable } = sung[at];
  const weight = weightOf(syllable, meter);
  const stressed = [sung[at - 1], sung[at + 1]].filter((neighbour) => neighbour?.stress === "primary").map((neighbour) => neighbour.syllable);
  const onTheBarStart = beatStrength(syllable.startTick, meter) === BEAT_STRENGTH.barStart;
  const heldLonger = stressed.every((neighbour) => neighbour.heldTicks < syllable.heldTicks);
  return stressed.length > 0 && stressed.every((neighbour) => weightOf(neighbour, meter) <= weight) && (onTheBarStart || heldLonger);
}

function weakOnStrongBeat(sung: readonly SungStress[], at: number, meter: Meter): Found | null {
  const { syllable, judged } = sung[at];
  if (!judged || !isWeakHeldOnAStrongBeat(sung[at], meter) || !outweighsItsStressedNeighbours(sung, at, meter)) return null;
  const what = judged.word.syllables.length > 1 ? `weak syllable "${syllable.text}"` : "weak word";
  return {
    word: judged.word,
    marked: [syllable],
    at: syllable,
    what: `${what} on ${strongBeatName(syllable.startTick, meter)}, held ${beatsHeld(syllable, meter)}, outweighing the stressed syllables beside it`,
    why: "a weak syllable held on a strong beat, heavier than the stressed syllables beside it, sounds stressed",
  };
}

export const stressesSung = (word: SungWord, stresses: readonly Stress[]): readonly Stress[] | null => {
  if (stresses.length === word.syllables.length) return stresses;
  return word.syllables.length === 1 ? [stresses.includes("primary") ? "primary" : "unstressed"] : null;
};

export const splitDisagrees = (word: SungWord, split: readonly string[]): boolean => split.length !== word.syllables.length;

export const stressesJudged = (word: SungWord, stresses: readonly Stress[], split: readonly string[] | undefined): readonly Stress[] | null => {
  if (split === undefined) return stressesSung(word, stresses);
  return !splitDisagrees(word, split) && stresses.length === split.length ? stresses : null;
};

const sungShown = (word: SungWord) => word.syllables.map((syllable) => syllable.text).join("-");

const splitNotSungTold = (word: SungWord, split: readonly string[]) =>
  `"${word.key}" typed ${splitShown(split)}, ${plural(split.length, "syllable")}, but sung on ${plural(word.syllables.length, "note")} (${sungShown(word)})`;

function notLinedUpTold(word: SungWord, { stresses, source }: WordStress, split: readonly string[] | undefined): string {
  if (split === undefined) return `${word.key} (${stresses.length} syllables on ${word.syllables.length} notes)`;
  const known = source === YOUR_MARK ? `your mark has ${plural(stresses.length, "syllable")}` : `${plural(stresses.length, "syllable")} known`;
  return `${word.key} (${known}, typed ${splitShown(split)})`;
}

export interface StressCheckInput {
  trackId: TrackId;
  words: readonly SungWord[];
  answers: ReadonlyMap<string, StressAnswer>;
  splits: Splits;
  places: PlacesMarked;
  meter: Meter;
}

type Verdict =
  | { readonly kind: "shared" }
  | { readonly kind: "unknown" }
  | { readonly kind: "notLinedUp"; readonly told: string; readonly split: readonly string[] | undefined }
  | { readonly kind: "splitNotSung"; readonly told: string }
  | { readonly kind: "judged"; readonly stresses: readonly Stress[]; readonly split: readonly string[] | undefined };

export const isSharedWord = (word: SungWord): boolean => word.syllables.some((syllable) => syllable.shared);

function verdictOn(word: SungWord, answer: StressAnswer | undefined, split: readonly string[] | undefined): Verdict {
  if (isSharedWord(word)) return { kind: "shared" };
  if (split !== undefined && splitDisagrees(word, split)) return { kind: "splitNotSung", told: splitNotSungTold(word, split) };
  if (!isKnown(answer)) return { kind: "unknown" };
  const stresses = stressesJudged(word, answer.stresses, split);
  if (!stresses) return { kind: "notLinedUp", told: notLinedUpTold(word, answer, split), split };
  return { kind: "judged", stresses, split };
}

const addOnce = (words: string[], word: string) => {
  if (!words.includes(word)) words.push(word);
};

export const firstNoteOf = (word: SungWord): NoteAsChecked => word.syllables[0].notes[0];

const hereOf = (word: SungWord, meter: Meter): WordHere => ({ word: word.key, where: barBeatOf(word.syllables[0].startTick, meter) });

function tally(check: StressCheck, word: SungWord, answer: StressAnswer | undefined, verdict: Verdict, meter: Meter): void {
  if (verdict.kind === "shared") {
    check.shared++;
    return;
  }
  check.words++;
  if (isYourMark(answer)) addOnce(check.yours, word.key);
  if (isYourMarkHere(answer)) check.here.push(hereOf(word, meter));
  if (isChosenWay(answer) && !check.chosen.some((each) => each.word === word.key)) check.chosen.push({ word: word.key, way: answer.said });
  if (isKnown(answer) && hasAChoice(word, answer, verdict) && !check.choices.some((each) => each.word === word.key)) check.choices.push({ word: word.key, ways: answer.ways });
  if (verdict.kind === "unknown") addOnce(check.unknown, word.key);
  if (verdict.kind === "notLinedUp") check.notLinedUp.push(verdict.told);
  if (verdict.kind === "splitNotSung") check.splitNotSung.push(verdict.told);
}

const judgedAs = (verdict: Verdict) => (verdict.kind === "judged" ? verdict.stresses.join() : null);

function hasAChoice(word: SungWord, answer: WordStress, verdict: Verdict): answer is WordStress & { ways: readonly Way[] } {
  const ways = answer.ways ?? [];
  if (verdict.kind !== "judged" && verdict.kind !== "notLinedUp") return false;
  return ways.slice(1).some((way) => {
    const stresses = stressesJudged(word, way.stresses, verdict.split);
    return stresses !== null && stresses.join() !== judgedAs(verdict);
  });
}

function sungAs(word: SungWord, verdict: Verdict): SungStress[] {
  if (verdict.kind !== "judged") return word.syllables.map((syllable) => ({ syllable, stress: null, judged: null }));
  const judgedWord = { word, stresses: verdict.stresses };
  return word.syllables.map((syllable, place) => ({ syllable, stress: verdict.stresses[place], judged: judgedWord }));
}

type AnswerOf = (word: SungWord) => StressAnswer | undefined;

export const answerHereOrForTheSong =
  (answers: ReadonlyMap<string, StressAnswer>, places: PlacesMarked): AnswerOf =>
  (word) =>
    answerAt(places, firstNoteOf(word), word.key) ?? answers.get(word.key);

function judged(words: readonly SungWord[], answerOf: AnswerOf, splits: Splits, meter: Meter): { check: StressCheck; sung: SungStress[] } {
  const check: StressCheck = { findings: [], unknown: [], notLinedUp: [], splitNotSung: [], yours: [], here: [], chosen: [], choices: [], shared: 0, words: 0 };
  const sung: SungStress[] = [];
  for (const word of words) {
    const answer = answerOf(word);
    const verdict = verdictOn(word, answer, splitOf(splits, word.key));
    tally(check, word, answer, verdict, meter);
    sung.push(...sungAs(word, verdict));
  }
  return { check, sung };
}

export function lyricStressCheck({ trackId, words, answers, splits, places, meter }: StressCheckInput): StressCheck {
  const { check, sung } = judged(words, answerHereOrForTheSong(answers, places), splits, meter);
  const found: Found[] = [];
  const wordsFound = new Set<SungWord>();
  sung.forEach(({ judged: judgedWord }, at) => {
    if (!judgedWord || wordsFound.has(judgedWord.word)) return;
    const mismatch = (judgedWord.word.syllables[0] === sung[at].syllable ? wrongSyllable(judgedWord, meter) : null) ?? weakOnStrongBeat(sung, at, meter);
    if (!mismatch) return;
    wordsFound.add(judgedWord.word);
    found.push(mismatch);
  });
  return { ...check, findings: found.map((each) => findingOf(trackId, meter, each)) };
}

export const MOST_FINDINGS_TOLD = 24;

export const MOST_RESULT_CHARACTERS = 4800;

const MOST_WORDS_LISTED = 30;


const listedWith = (items: readonly string[], between: string) =>
  items.length > MOST_WORDS_LISTED ? `${items.slice(0, MOST_WORDS_LISTED).join(between)} and ${items.length - MOST_WORDS_LISTED} more` : items.join(between);

const listed = (items: readonly string[]) => listedWith(items, ", ");

const mismatchesCounted = (count: number) => (count === 0 ? "no stress mismatches" : `${count} stress mismatch${count === 1 ? "" : "es"}`);

const findingLines = (findings: readonly Finding[]): string[] => [
  ...findings.slice(0, MOST_FINDINGS_TOLD).map(({ bar, beat, about, what }) => `bar ${bar} beat ${beat} "${about}": ${what}`),
  ...(findings.length > MOST_FINDINGS_TOLD ? [`and ${findings.length - MOST_FINDINGS_TOLD} more`] : []),
  ...[...new Set(findings.map((finding) => finding.why))].map((why) => `Why: ${why}.`),
];


const chosenTold = (chosen: readonly WordSaid[]) => listedWith(chosen.map(({ word, way }) => `"${word}" ${way.spelled}`), ", ");

const choicesTold = (choices: readonly ChoiceFound[]) => listedWith(choices.map(({ word, ways }) => `"${word}" ${waysNumbered(ways)}`), "; ");

const hereTold = (here: readonly WordHere[], trackName: string) => listed(here.map(({ word, where }) => `"${word}" at ${where} on ${trackName}`));

const wordsNotJudgedLines = ({ unknown, notLinedUp, splitNotSung, yours, here, chosen, choices, shared }: StressCheck, trackName: string): string[] =>
  [
    here.length > 0 ? `Stressed there as the user marked them at one place, which wins there over their mark for the whole song: ${hereTold(here, trackName)}.` : "",
    yours.length > 0 ? `Stressed as the user marked them by hand, which wins over any dictionary: ${listed(yours)}.` : "",
    chosen.length > 0 ? `Said the way the user chose: ${chosenTold(chosen)}.` : "",
    choices.length > 0 ? `Said more than one way, none chosen, judged by the first: ${choicesTold(choices)}.` : "",
    unknown.length > 0 ? `Unknown words, not judged: ${listed(unknown)}.` : "",
    splitNotSung.length > 0 ? `Typed syllables that don't match the notes they are sung on, not judged: ${listed(splitNotSung)}.` : "",
    notLinedUp.length > 0 ? `Not lined up with their notes, not judged: ${listed(notLinedUp)}.` : "",
    shared > 0 ? `${plural(shared, "note")} sing several words at once, not judged.` : "",
  ].filter((line) => line !== "");

export function stressCheckTold(check: StressCheck, where: string, trackName: string): string {
  const head = `Checked ${check.words} sung words ${where}: ${mismatchesCounted(check.findings.length)}.`;
  return [head, ...findingLines(check.findings), ...wordsNotJudgedLines(check, trackName)].join("\n");
}
