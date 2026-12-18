import type { StressOverrides, SyllableSplits } from "../../bridge";
import { overridesListed } from "./overrides";
import type { Stress } from "./port";
import { splitsListed } from "./splits";

export interface WordMarked {
  language: string;
  word: string;
  stresses: readonly Stress[] | null;
  syllables: readonly string[] | null;
}

const entryKey = ({ language, word }: { language: string; word: string }) => `${language} ${word}`;

const byText = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);

const inOrder = (a: WordMarked, b: WordMarked) => byText(a.language, b.language) || byText(a.word, b.word);

export function wordsMarked(overrides: StressOverrides, splits: SyllableSplits): WordMarked[] {
  const marked = new Map<string, WordMarked>();
  for (const { language, word, stresses } of overridesListed(overrides)) marked.set(entryKey({ language, word }), { language, word, stresses, syllables: null });
  for (const { language, word, syllables } of splitsListed(splits)) {
    const key = entryKey({ language, word });
    marked.set(key, { language, word, stresses: marked.get(key)?.stresses ?? null, syllables });
  }
  return [...marked.values()].sort(inOrder);
}
