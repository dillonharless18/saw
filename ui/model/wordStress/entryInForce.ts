import { spelledAlike, stressesOfDigits, UNKNOWN, withoutEndApostrophes, type StressAnswers } from "./port";

export type SavedEntries = "marks" | "ways" | "word lists" | "dictionary" | "splits";

export type Holds = (key: string) => boolean;

const asSpelledThenBare = (key: string): readonly string[] => [...new Set([key, withoutEndApostrophes(key)])];

const bareOnly = (key: string): readonly string[] => [withoutEndApostrophes(key)];

const KEYS_LOOKED_UP: Readonly<Record<SavedEntries, (key: string) => readonly string[]>> = {
  marks: asSpelledThenBare,
  ways: asSpelledThenBare,
  "word lists": asSpelledThenBare,
  dictionary: asSpelledThenBare,
  splits: bareOnly,
};

export const isSavedIn =
  (entries: Readonly<Record<string, unknown>> | undefined): Holds =>
  (key) =>
    entries !== undefined && Object.hasOwn(entries, key);

export const entryInForce = (saved: SavedEntries, holds: Holds, key: string): string | undefined => KEYS_LOOKED_UP[saved](key).find(holds);

export const savedKey = (saved: SavedEntries, key: string): string => KEYS_LOOKED_UP[saved](key)[0];

export const keyToSave = (saved: SavedEntries, holds: Holds, key: string): string => entryInForce(saved, holds, key) ?? savedKey(saved, key);

export const placeMarkHolds = (marked: string, word: string): boolean => spelledAlike(marked, word);

export function digitsAnswers(source: string, saved: "marks" | "word lists", digitsByWord: Readonly<Record<string, string>>, words: readonly string[]): StressAnswers {
  return new Map(
    [...new Set(words)].map((word) => {
      const found = entryInForce(saved, isSavedIn(digitsByWord), word);
      return [word, found === undefined ? UNKNOWN : stressesOfDigits(source, digitsByWord[found])];
    }),
  );
}
