import type { SyllableSplits } from "../../bridge";
import { listedInWordOrder } from "./inWordOrder";
import { entryInForce, savedKey } from "./entryInForce";
import { lettersKept, oneWordKey, withoutEndApostrophes } from "./port";

export type Splits = ReadonlyMap<string, readonly string[]>;

export const NO_SPLITS: Splits = new Map();

export const NO_SYLLABLE_SPLITS: SyllableSplits = {};

const SYLLABLE_MARK = "-";

export const MOST_TYPED_SYLLABLES = 16;

export const syllablesOf = (typed: string): string[] => typed.split(SYLLABLE_MARK);

export const splitShown = (syllables: readonly string[]): string => syllables.join(SYLLABLE_MARK);

export const splitsIn = (splits: SyllableSplits, language: string): Splits =>
  new Map(Object.entries(splits[language] ?? {}).map(([word, typed]) => [word, syllablesOf(typed)]));

export function splitOf(splits: Splits, key: string): readonly string[] | undefined {
  const found = entryInForce("splits", (tried) => splits.has(tried), key);
  return found === undefined ? undefined : splits.get(found);
}

export const splitInForce = (splits: SyllableSplits, language: string, word: string): readonly string[] | null => splitOf(splitsIn(splits, language), word) ?? null;

export type Refused = { refused: string };

export type SplitTyped = { syllables: string } | Refused;

const DASHES_TYPED_FOR_HYPHENS = /[–—]/g;

const SOUNDED = /[\p{L}\p{N}]/u;

const eachSyllablesLetters = (typed: string): string => splitShown(syllablesOf(typed.trim().replace(DASHES_TYPED_FOR_HYPHENS, SYLLABLE_MARK)).map(lettersKept));

const syllableKeys = (typed: string): string[] => syllablesOf(withoutEndApostrophes(eachSyllablesLetters(typed)));

export function splitTyped(word: string, typed: string): SplitTyped {
  const syllables = syllableKeys(typed);
  const spells = syllables.every((syllable) => SOUNDED.test(syllable)) && syllables.join("") === withoutEndApostrophes(word);
  if (!spells || syllables.length > MOST_TYPED_SYLLABLES)
    return { refused: `"${typed}" is not "${word}" split by hyphens, such as ${exampleOf(word)}, in up to ${MOST_TYPED_SYLLABLES} syllables.` };
  return { syllables: splitShown(syllables) };
}

export interface WordSplit {
  word: string;
  syllables: string;
}

export type WordSplitTyped = WordSplit | Refused;

export const splitKeyToSave = (word: string): string => savedKey("splits", word);

export function splitKey(typed: unknown): string | null {
  const key = oneWordKey(typed);
  return key === null ? null : splitKeyToSave(key);
}

export function wordSplitTyped(typed: string): WordSplitTyped {
  const word = splitKey(typed);
  if (word === null) return { refused: 'Type one word split by hyphens, such as "to-mor-row".' };
  const split = splitTyped(word, typed);
  return "refused" in split ? split : { word, syllables: split.syllables };
}

function exampleOf(word: string): string {
  const letters = [...word];
  const half = Math.ceil(letters.length / 2);
  return letters.length < 2 ? `"${word}"` : `"${letters.slice(0, half).join("")}-${letters.slice(half).join("")}"`;
}

export interface ListedSplit {
  language: string;
  word: string;
  syllables: readonly string[];
}

export const splitsListed = (splits: SyllableSplits): ListedSplit[] =>
  listedInWordOrder(splits, (language, word, typed) => [{ language, word, syllables: syllablesOf(typed) }]);
