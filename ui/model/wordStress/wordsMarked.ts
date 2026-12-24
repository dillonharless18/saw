import type { ProjectView } from "../../bridge";
import { NO_OVERRIDES, overridesListed } from "./overrides";
import { isOneOf } from "../toolRequests";
import { LANGUAGES, type Language, type Stress } from "./port";
import { NO_SYLLABLE_SPLITS, splitsListed } from "./splits";

export type WordMarks = Pick<ProjectView, "stressOverrides" | "syllableSplits">;

export const NO_WORD_MARKS: WordMarks = { stressOverrides: NO_OVERRIDES, syllableSplits: NO_SYLLABLE_SPLITS };

export interface WordMarked {
  language: string;
  word: string;
  stresses: readonly Stress[] | null;
  syllables: readonly string[] | null;
}

const entryKey = ({ language, word }: { language: string; word: string }) => `${language} ${word}`;

const byText = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);

const inOrder = (a: WordMarked, b: WordMarked) => byText(a.language, b.language) || byText(a.word, b.word);

export function wordsMarked({ stressOverrides, syllableSplits }: WordMarks): WordMarked[] {
  const marked = new Map<string, WordMarked>();
  for (const { language, word, stresses } of overridesListed(stressOverrides)) marked.set(entryKey({ language, word }), { language, word, stresses, syllables: null });
  for (const { language, word, syllables } of splitsListed(syllableSplits)) {
    const key = entryKey({ language, word });
    marked.set(key, { language, word, stresses: marked.get(key)?.stresses ?? null, syllables });
  }
  return [...marked.values()].sort(inOrder);
}

const OFFERED_FIRST: Language = "en";

export function languageOffered(marked: readonly WordMarked[]): Language {
  const [only, ...others] = new Set(marked.map(({ language }) => language));
  return others.length === 0 && isOneOf(LANGUAGES, only) ? only : OFFERED_FIRST;
}
