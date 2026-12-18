import type { NoteView, ProjectView, StressOverrides, TrackId } from "../bridge";
import { stillAsChecked, type Finding, type NoteAsChecked } from "./findings";
import { stressesSung, type SungWord } from "./lyricStress";
import { checkLyricStress, type StressCheckAsked, type StressChecked } from "./lyricStressRun";
import { invalidInput, isOneOf, type Checked } from "./toolRequests";
import { overridesListed, overridesOf, YOUR_MARK } from "./wordStress/overrides";
import { isKnown, LANGUAGES, stressDigits, thenAskingTheRest, UNKNOWN, wordKey, type Language, type Stress, type StressAnswers, type StressBatch } from "./wordStress/port";

export interface KeptStressCheck {
  trackId: TrackId;
  asked: StressCheckAsked;
  words: readonly SungWord[];
  answers: StressAnswers;
  findings: readonly Finding[];
}

export interface StressMark {
  language: Language;
  word: string;
  syllable: number;
  syllablesSung: number;
  stress: Stress | null;
  wordStresses: readonly Stress[] | null;
  yours: boolean;
  note: NoteAsChecked;
}

export const keptCheck = (asked: StressCheckAsked, { trackId, words, answers, findings }: StressChecked): KeptStressCheck => ({
  trackId,
  asked,
  words,
  answers,
  findings,
});

const isSharedWord = (word: SungWord) => word.syllables.some((syllable) => syllable.shared);

function marksOfWord(word: SungWord, check: KeptStressCheck): StressMark[] {
  const answer = check.answers.get(word.key);
  const wordStresses = isKnown(answer) ? stressesSung(word, answer.stresses) : null;
  const yours = isKnown(answer) && answer.source === YOUR_MARK;
  return word.syllables.map((syllable, at) => ({
    language: check.asked.language,
    word: word.key,
    syllable: at,
    syllablesSung: word.syllables.length,
    stress: wordStresses?.[at] ?? null,
    wordStresses,
    yours,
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

const notYours = (answers: StressAnswers): StressBatch => ({
  name: "the check's own answers",
  async stressesOf(words) {
    return new Map(
      words.map((word) => {
        const answer = answers.get(word);
        return [word, isKnown(answer) && answer.source !== YOUR_MARK ? answer : UNKNOWN];
      }),
    );
  },
});

export async function rechecked(project: ProjectView, kept: KeptStressCheck, dictionaries: StressBatch): Promise<KeptStressCheck | null> {
  const source = thenAskingTheRest(overridesOf(project.stressOverrides), thenAskingTheRest(notYours(kept.answers), dictionaries));
  try {
    return keptCheck(kept.asked, await checkLyricStress(project, kept.asked, source));
  } catch {
    return null;
  }
}

export const MARK_ACTIONS = ["list", "set", "clear"] as const;

export type MarkAsked = { action: "list" } | { action: "set" | "clear"; language: Language; word: string; stresses: string };

const STRESS_DIGITS_ASKED = /^[012]{1,16}$/;

export function markAsked(input: unknown): Checked<MarkAsked> {
  const { action, language, word, stresses } = (input ?? {}) as Record<string, unknown>;
  if (!isOneOf(MARK_ACTIONS, action)) return invalidInput(`action must be one of: ${MARK_ACTIONS.join(", ")}.`);
  if (action === "list") return { request: { action } };
  if (!isOneOf(LANGUAGES, language)) return invalidInput(`language must be one of: ${LANGUAGES.join(", ")}.`);
  const key = typeof word === "string" ? wordKey(word) : "";
  if (key === "" || /\s/.test(String(word).trim())) return invalidInput("word must be one word, as it is written.");
  if (action === "clear") return { request: { action, language, word: key, stresses: "" } };
  if (typeof stresses !== "string" || !STRESS_DIGITS_ASKED.test(stresses))
    return invalidInput("stresses must be one digit per syllable as sung: 1 for the stressed syllable, 0 for a weak one, 2 for a secondary stress.");
  return { request: { action, language, word: key, stresses } };
}

const syllablesWorded = (digits: string) => {
  const strong = digits.indexOf("1");
  const count = `${digits.length} syllable${digits.length === 1 ? "" : "s"}`;
  return strong < 0 ? `${count}, none stressed` : `${count}, stressed on the ${ordinal(strong + 1)}`;
};

const ordinal = (n: number) => `${n}${n % 10 === 1 && n % 100 !== 11 ? "st" : n % 10 === 2 && n % 100 !== 12 ? "nd" : n % 10 === 3 && n % 100 !== 13 ? "rd" : "th"}`;

export function marksTold(overrides: StressOverrides): string {
  const listed = overridesListed(overrides).map(({ language, word, stresses }) => `${language} "${word}": ${stressDigits(stresses)} (${syllablesWorded(stressDigits(stresses))})`);
  return listed.length === 0 ? "The user has marked no word's stress in this project." : `The user's stress marks in this project:\n${listed.join("\n")}`;
}

export function markDoneTold(asked: MarkAsked, overrides: StressOverrides): string {
  if (asked.action === "list") return marksTold(overrides);
  const done =
    asked.action === "set"
      ? `Marked "${asked.word}" (${asked.language}) as ${asked.stresses}: ${syllablesWorded(asked.stresses)}.`
      : `Cleared the mark on "${asked.word}" (${asked.language}); the dictionaries judge it again.`;
  return `${done} The marks and mismatches of checks already run follow it in the piano roll.\n${marksTold(overrides)}`;
}
