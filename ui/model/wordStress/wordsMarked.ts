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

const inOrder = (a: WordMarked, b: WordMarked) => (a.language === b.language ? (a.word < b.word ? -1 : a.word > b.word ? 1 : 0) : a.language < b.language ? -1 : 1);

export function wordsMarked(overrides: StressOverrides, splits: SyllableSplits): WordMarked[] {
  const marked = new Map<string, WordMarked>();
  for (const { language, word, stresses } of overridesListed(overrides)) marked.set(entryKey({ language, word }), { language, word, stresses, syllables: null });
  for (const { language, word, syllables } of splitsListed(splits)) {
    const key = entryKey({ language, word });
    marked.set(key, { language, word, stresses: marked.get(key)?.stresses ?? null, syllables });
  }
  return [...marked.values()].sort(inOrder);
}
