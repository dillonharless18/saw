import { spelledAlike, stressesOfDigits, UNKNOWN, withoutEndApostrophes, type StressAnswers } from "./port";

export type KindOfEntries = "marks" | "ways" | "word lists" | "dictionary" | "splits";

export type HasKey = (key: string) => boolean;

const asSpelledThenBare = (key: string): readonly string[] => [...new Set([key, withoutEndApostrophes(key)])];

const bareOnly = (key: string): readonly string[] => [withoutEndApostrophes(key)];

const KEYS_LOOKED_UP: Readonly<Record<KindOfEntries, (key: string) => readonly string[]>> = {
  marks: asSpelledThenBare,
  ways: asSpelledThenBare,
  "word lists": asSpelledThenBare,
  dictionary: asSpelledThenBare,
  splits: bareOnly,
};

export const isSavedIn =
  (entries: Readonly<Record<string, unknown>> | undefined): HasKey =>
  (key) =>
    entries !== undefined && Object.hasOwn(entries, key);

export const entryInForce = (kind: KindOfEntries, hasKey: HasKey, key: string): string | undefined => KEYS_LOOKED_UP[kind](key).find(hasKey);

export const savedKey = (kind: KindOfEntries, key: string): string => KEYS_LOOKED_UP[kind](key)[0];

export const keyToSave = (kind: KindOfEntries, hasKey: HasKey, key: string): string => entryInForce(kind, hasKey, key) ?? savedKey(kind, key);

export const placeMarkHolds = (marked: string, word: string): boolean => spelledAlike(marked, word);

export function digitsAnswers(source: string, kind: "marks" | "word lists", digitsByWord: Readonly<Record<string, string>>, words: readonly string[]): StressAnswers {
  return new Map(
    [...new Set(words)].map((word) => {
      const found = entryInForce(kind, isSavedIn(digitsByWord), word);
      return [word, found === undefined ? UNKNOWN : stressesOfDigits(source, digitsByWord[found])];
    }),
  );
}
