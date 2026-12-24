import type { SyllableSplits } from "../../bridge";
import { oneWordKey, wordKey } from "./port";

export type Splits = ReadonlyMap<string, readonly string[]>;

export const NO_SPLITS: Splits = new Map();

export const NO_SYLLABLE_SPLITS: SyllableSplits = {};

const SYLLABLE_MARK = "-";

export const MOST_TYPED_SYLLABLES = 16;

export const syllablesOf = (typed: string): string[] => typed.split(SYLLABLE_MARK);

export const splitShown = (syllables: readonly string[]): string => syllables.join(SYLLABLE_MARK);

export const splitsIn = (splits: SyllableSplits, language: string): Splits =>
  new Map(Object.entries(splits[language] ?? {}).map(([word, typed]) => [word, syllablesOf(typed)]));

export type Refused = { refused: string };

export type SplitTyped = { syllables: string } | Refused;

const DASHES_TYPED_FOR_HYPHENS = /[–—]/g;

export function splitTyped(word: string, typed: string): SplitTyped {
  const syllables = syllablesOf(typed.trim().replace(DASHES_TYPED_FOR_HYPHENS, SYLLABLE_MARK)).map(wordKey);
  const spells = syllables.every((syllable) => syllable !== "") && syllables.join("") === word;
  if (!spells || syllables.length > MOST_TYPED_SYLLABLES)
    return { refused: `"${typed}" is not "${word}" split by hyphens, such as ${exampleOf(word)}, in up to ${MOST_TYPED_SYLLABLES} syllables.` };
  return { syllables: splitShown(syllables) };
}

export interface WordSplit {
  word: string;
  syllables: string;
}

export type WordSplitTyped = WordSplit | Refused;

export function wordSplitTyped(typed: string): WordSplitTyped {
  const word = oneWordKey(typed);
  if (word === null) return { refused: 'Type one word split by hyphens, such as "to-mor-row".' };
  const split = splitTyped(word, typed);
  return "refused" in split ? split : { word, syllables: split.syllables };
}

const exampleOf = (word: string) => (word.length < 2 ? `"${word}"` : `"${word.slice(0, Math.ceil(word.length / 2))}-${word.slice(Math.ceil(word.length / 2))}"`);

export interface ListedSplit {
  language: string;
  word: string;
  syllables: readonly string[];
}

export const splitsListed = (splits: SyllableSplits): ListedSplit[] =>
  Object.keys(splits)
    .sort()
    .flatMap((language) =>
      Object.keys(splits[language])
        .sort()
        .map((word) => ({ language, word, syllables: syllablesOf(splits[language][word]) })),
    );
