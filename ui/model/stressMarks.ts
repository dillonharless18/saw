import type { NoteView, PlaceRef, ProjectView, StressOverrides, TrackId } from "../bridge";
import { stillAsChecked, type Finding, type NoteAsChecked } from "./findings";
import { firstNoteOf, isSharedWord, splitDisagrees, stressesJudged, type SungWord } from "./lyricStress";
import { checkLyricStress, stressCheckPlan, wordsToAsk, type StressCheckAsked, type StressChecked } from "./lyricStressRun";
import { isYourMark, overridesKey, overridesOf } from "./wordStress/overrides";
import { isSavedIn, keyToSave } from "./wordStress/entryInForce";
import { isKnown, stressDigits, thenAskingTheRest, UNKNOWN, type Language, type Stress, type StressAnswers, type StressBatch } from "./wordStress/port";
import { splitOf, splitsListed, type Splits } from "./wordStress/splits";
import { chosenWaysOf, isChosenWay, waysListed } from "./wordStress/ways";
import type { WordMarks, WordNamed } from "./wordStress/wordsMarked";
import { answerAt, placeOf, placesKey, type PlacesMarked } from "./wordStress/places";

export const wordMarksKey = ({ stressOverrides, syllableSplits, wordWays, placeStresses }: WordMarks): string =>
  `${overridesKey(stressOverrides)} ${JSON.stringify(splitsListed(syllableSplits))} ${JSON.stringify(waysListed(wordWays).map(({ language, word, way }) => [language, word, way.sounds]))} ${placesKey(placeStresses)}`;

export interface KeptStressCheck {
  trackId: TrackId;
  asked: StressCheckAsked;
  words: readonly SungWord[];
  answers: StressAnswers;
  splits: Splits;
  places: PlacesMarked;
  beneath: StressAnswers;
  judgedWith: string;
  findings: readonly Finding[];
  choices: readonly string[];
}

export type MarkReach = "song" | "here";

export interface StressMark {
  place: PlaceRef;
  language: Language;
  word: string;
  syllable: number;
  syllablesSung: number;
  stress: Stress | null;
  wordStresses: readonly Stress[] | null;
  wholeSongStresses: readonly Stress[] | null;
  answered: boolean;
  yours: boolean;
  here: boolean;
  splitNotSung: readonly string[] | null;
  note: NoteAsChecked;
}

const answersBeneath = (before: StressAnswers, answers: StressAnswers): StressAnswers =>
  new Map([...before, ...[...answers].filter(([, answer]) => isKnown(answer) && !isYourMark(answer) && !isChosenWay(answer))]);

export const keptCheck = (
  asked: StressCheckAsked,
  { trackId, words, answers, splits, places, findings, choices }: StressChecked,
  marks: WordMarks,
  before: StressAnswers = new Map(),
): KeptStressCheck => ({
  trackId,
  asked,
  words,
  answers,
  splits,
  places,
  beneath: answersBeneath(before, answers),
  judgedWith: wordMarksKey(marks),
  findings,
  choices,
});

export const wordsWithAChoice = (checks: Iterable<KeptStressCheck>): WordNamed[] =>
  [...checks].flatMap((check) => check.choices.map((word) => ({ language: check.asked.language, word })));

export const isJudgedWith = (check: KeptStressCheck, marks: WordMarks): boolean => check.judgedWith === wordMarksKey(marks);

function marksOfWord(word: SungWord, check: KeptStressCheck): StressMark[] {
  const forTheSong = check.answers.get(word.key);
  const atThisPlace = answerAt(check.places, firstNoteOf(word), word.key);
  const answer = atThisPlace ?? forTheSong;
  const split = splitOf(check.splits, word.key);
  const splitNotSung = split !== undefined && splitDisagrees(word, split) ? split : null;
  const judgedBy = (each: typeof answer) => (isKnown(each) ? stressesJudged(word, each.stresses, split) : null);
  const wordStresses = judgedBy(answer);
  const here = atThisPlace !== undefined;
  const yours = here || isYourMark(answer);
  return word.syllables.map((syllable, at) => ({
    place: placeOf(check.trackId, firstNoteOf(word)),
    language: check.asked.language,
    word: word.key,
    syllable: at,
    syllablesSung: word.syllables.length,
    stress: wordStresses?.[at] ?? null,
    wordStresses,
    wholeSongStresses: judgedBy(forTheSong),
    answered: isKnown(answer),
    yours,
    here,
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

export const markCycled = ({ wholeSongStresses, syllablesSung, syllable }: StressMark): string =>
  stressDigits(cycledAt(wholeSongStresses ?? allWeak(syllablesSung), syllable));

export const wholeSongMarkSet = (mark: StressMark, overrides: StressOverrides): { word: string; stresses: string } => ({
  word: keyToSave("marks", isSavedIn(overrides[mark.language]), mark.word),
  stresses: markCycled(mark),
});

export const markCycledHere = ({ wordStresses, syllablesSung, syllable }: StressMark): string =>
  stressDigits(cycledAt(wordStresses ?? allWeak(syllablesSung), syllable));

export const yourMarksThen = (marks: WordMarks, rest: StressBatch): StressBatch =>
  thenAskingTheRest(overridesOf(marks.stressOverrides), thenAskingTheRest(chosenWaysOf(marks.wordWays), rest));

export const beneathYourMarks = (sharedList: StressBatch, dictionaries: StressBatch, songsOwn: StressBatch): StressBatch =>
  thenAskingTheRest(sharedList, thenAskingTheRest(dictionaries, songsOwn));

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

export async function rechecked(project: ProjectView, kept: KeptStressCheck, beneath: StressBatch): Promise<KeptStressCheck | null> {
  if (!stillLinedUp(project, kept.asked)) return null;
  const source = yourMarksThen(project, thenAskingTheRest(answeredBefore(kept.beneath), beneath));
  return keptCheck(kept.asked, await checkLyricStress(project, kept.asked, source), project, kept.beneath);
}
