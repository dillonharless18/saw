import type { StressOverrides } from "../../bridge";
import { listedInWordOrder } from "./inWordOrder";
import { isKnown, keyFoundIn, stressesOfDigits, UNKNOWN, type Stress, type StressAnswer, type StressBatch } from "./port";

export const YOUR_MARK = "your mark";

export const isYourMark = (answer: StressAnswer | undefined): boolean => isKnown(answer) && answer.source === YOUR_MARK;

export const NO_OVERRIDES: StressOverrides = {};

export const overridesKey = (overrides: StressOverrides): string => JSON.stringify(overridesListed(overrides));

export function overridesOf(overrides: StressOverrides): StressBatch {
  return {
    name: "your marks",
    async stressesOf(words, language) {
      const marked = overrides[language] ?? {};
      return new Map(
        [...new Set(words)].map((word) => {
          const found = keyFoundIn(marked, word);
          return [word, found === undefined ? UNKNOWN : stressesOfDigits(YOUR_MARK, marked[found])];
        }),
      );
    },
  };
}

export const markedKeyOf = (overrides: StressOverrides, language: string, word: string): string => keyFoundIn(overrides[language] ?? {}, word) ?? word;

export interface ListedOverride {
  language: string;
  word: string;
  stresses: readonly Stress[];
}

export const overridesListed = (overrides: StressOverrides): ListedOverride[] =>
  listedInWordOrder(overrides, (language, word, digits) => {
    const answer = stressesOfDigits(YOUR_MARK, digits);
    return isKnown(answer) ? [{ language, word, stresses: answer.stresses }] : [];
  });
