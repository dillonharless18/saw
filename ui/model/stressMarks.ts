import type { NoteView, ProjectView, TrackId } from "../bridge";
import { stillAsChecked, type Finding, type NoteAsChecked } from "./findings";
import { isSharedWord, splitDisagrees, stressesJudged, type SungWord } from "./lyricStress";
import { checkLyricStress, stressCheckPlan, wordsToAsk, type StressCheckAsked, type StressChecked } from "./lyricStressRun";
import { isYourMark, overridesKey, overridesOf } from "./wordStress/overrides";
import { isKnown, stressDigits, thenAskingTheRest, UNKNOWN, type Language, type Stress, type StressAnswers, type StressBatch } from "./wordStress/port";
import { splitsListed, type Splits } from "./wordStress/splits";
import type { WordMarks } from "./wordStress/wordsMarked";

export const wordMarksKey = ({ stressOverrides, syllableSplits }: WordMarks): string => `${overridesKey(stressOverrides)} ${JSON.stringify(splitsListed(syllableSplits))}`;

export interface KeptStressCheck {
  trackId: TrackId;
  asked: StressCheckAsked;
  words: readonly SungWord[];
  answers: StressAnswers;
  splits: Splits;
  beneath: StressAnswers;
  judgedWith: string;
  findings: readonly Finding[];
}

export interface StressMark {
  language: Language;
  word: string;
  syllable: number;
  syllablesSung: number;
  stress: Stress | null;
  wordStresses: readonly Stress[] | null;
  answered: boolean;
  yours: boolean;
  splitNotSung: readonly string[] | null;
  note: NoteAsChecked;
}

const answersBeneath = (before: StressAnswers, answers: StressAnswers): StressAnswers =>
  new Map([...before, ...[...answers].filter(([, answer]) => isKnown(answer) && !isYourMark(answer))]);

export const keptCheck = (
  asked: StressCheckAsked,
  { trackId, words, answers, splits, findings }: StressChecked,
  marks: WordMarks,
  before: StressAnswers = new Map(),
): KeptStressCheck => ({
  trackId,
  asked,
  words,
  answers,
  splits,
  beneath: answersBeneath(before, answers),
  judgedWith: wordMarksKey(marks),
  findings,
});

export const isJudgedWith = (check: KeptStressCheck, marks: WordMarks): boolean => check.judgedWith === wordMarksKey(marks);

function marksOfWord(word: SungWord, check: KeptStressCheck): StressMark[] {
  const answer = check.answers.get(word.key);
  const split = check.splits.get(word.key);
  const splitNotSung = split !== undefined && splitDisagrees(word, split) ? split : null;
  const wordStresses = isKnown(answer) ? stressesJudged(word, answer.stresses, split) : null;
  const yours = isYourMark(answer);
  return word.syllables.map((syllable, at) => ({
    language: check.asked.language,
    word: word.key,
    syllable: at,
    syllablesSung: word.syllables.length,
    stress: wordStresses?.[at] ?? null,
    wordStresses,
    answered: isKnown(answer),
    yours,
    splitNotSung,
    note: syllable.notes[0],
  }));
}

export const stressMarksOf = (check: KeptStressCheck): StressMark[] => check.words.filter((word) => !isSharedWord(word)).flatMap((word) => marksOfWord(word, check));

export function stressMarksOnRoll(checks: ReadonlyMap<TrackId, KeptStressCheck>, trackId: TrackId | null, notes: readonly NoteView[]): StressMark[] {
  const check = trackId === null ? undefined : checks.get(trackId);
  if (!check) return [];
  const unchangedNow = stillAsChecked(notes);
  return stressMarksOf(check).filter((mark) => unchangedNow(mark.note));
}

const allWeak = (syllables: number): Stress[] => Array.from({ length: syllables }, () => "unstressed");

const withStressAt = (stresses: readonly Stress[], at: number, set: Stress): Stress[] =>
  stresses.map((stress, place) => (place === at ? set : set === "primary" && stress === "primary" ? "unstressed" : stress));

const NEXT_ON_CLICK: Readonly<Record<Stress, Stress>> = { primary: "secondary", secondary: "unstressed", unstressed: "primary" };

export const nextOnClick = (stress: Stress | null): Stress => NEXT_ON_CLICK[stress ?? "unstressed"];

const cycledAt = (stresses: readonly Stress[], at: number): Stress[] => withStressAt(stresses, at, nextOnClick(stresses[at]));

export const markCycled = ({ wordStresses, syllablesSung, syllable }: StressMark): string =>
  stressDigits(cycledAt(wordStresses ?? allWeak(syllablesSung), syllable));

export const yourMarksThen = (marks: WordMarks, rest: StressBatch): StressBatch => thenAskingTheRest(overridesOf(marks.stressOverrides), rest);

const answeredBefore = (beneath: StressAnswers): StressBatch => ({
  name: "the check's earlier answers",
  async stressesOf(words) {
    return new Map(words.map((word) => [word, beneath.get(word) ?? UNKNOWN]));
  },
});

export function stillLinedUp(project: ProjectView, asked: StressCheckAsked): boolean {
  const plan = stressCheckPlan(project, asked);
  return "request" in plan && "request" in wordsToAsk(plan.request, asked);
}

export async function rechecked(project: ProjectView, kept: KeptStressCheck, dictionaries: StressBatch): Promise<KeptStressCheck | null> {
  if (!stillLinedUp(project, kept.asked)) return null;
  const source = yourMarksThen(project, thenAskingTheRest(answeredBefore(kept.beneath), dictionaries));
  return keptCheck(kept.asked, await checkLyricStress(project, kept.asked, source), project, kept.beneath);
}
