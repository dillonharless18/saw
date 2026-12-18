import type { NoteView, ProjectView, TrackId } from "../bridge";
import { stillAsChecked, type Finding, type NoteAsChecked } from "./findings";
import { splitDisagrees, stressesJudged, type SungWord } from "./lyricStress";
import { checkLyricStress, stressCheckPlan, wordsToAsk, type StressCheckAsked, type StressChecked } from "./lyricStressRun";
import { overridesKey, overridesOf, YOUR_MARK } from "./wordStress/overrides";
import { isKnown, stressDigits, thenAskingTheRest, UNKNOWN, type Language, type Stress, type StressAnswer, type StressAnswers, type StressBatch } from "./wordStress/port";
import { splitsListed, type Splits } from "./wordStress/splits";

export type WordMarks = Pick<ProjectView, "stressOverrides" | "syllableSplits">;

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

const isYours = (answer: StressAnswer | undefined) => isKnown(answer) && answer.source === YOUR_MARK;

const answersBeneath = (before: StressAnswers, answers: StressAnswers): StressAnswers =>
  new Map([...before, ...[...answers].filter(([, answer]) => isKnown(answer) && !isYours(answer))]);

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

const isSharedWord = (word: SungWord) => word.syllables.some((syllable) => syllable.shared);

function marksOfWord(word: SungWord, check: KeptStressCheck): StressMark[] {
  const answer = check.answers.get(word.key);
  const split = check.splits.get(word.key);
  const splitNotSung = split !== undefined && splitDisagrees(word, split) ? split : null;
  const wordStresses = isKnown(answer) ? stressesJudged(word, answer.stresses, split) : null;
  const yours = isYours(answer);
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

function cycledAt(stresses: readonly Stress[], at: number): Stress[] {
  if (stresses[at] === "primary") return stresses.map((stress, place) => (place === at ? "unstressed" : stress));
  return stresses.map((stress, place) => (place === at ? "primary" : stress === "primary" ? "unstressed" : stress));
}

export const markCycled = ({ wordStresses, syllablesSung, syllable }: StressMark): string =>
  stressDigits(cycledAt(wordStresses ?? allWeak(syllablesSung), syllable));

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
  const source = thenAskingTheRest(overridesOf(project.stressOverrides), thenAskingTheRest(answeredBefore(kept.beneath), dictionaries));
  return keptCheck(kept.asked, await checkLyricStress(project, kept.asked, source), project, kept.beneath);
}
