import type { StressOverrides } from "../../bridge";
import { isKnown, stressesOfDigits, UNKNOWN, type Stress, type StressAnswer, type StressBatch } from "./port";

export const YOUR_MARK = "your mark";

export const isYourMark = (answer: StressAnswer | undefined): boolean => isKnown(answer) && answer.source === YOUR_MARK;

export const NO_OVERRIDES: StressOverrides = {};

export const overridesKey = (overrides: StressOverrides): string => JSON.stringify(overridesListed(overrides));

export function overridesOf(overrides: StressOverrides): StressBatch {
  return {
    name: "your marks",
    async stressesOf(words, language) {
      const marked = overrides[language] ?? {};
      return new Map([...new Set(words)].map((word) => [word, Object.hasOwn(marked, word) ? stressesOfDigits(YOUR_MARK, marked[word]) : UNKNOWN]));
    },
  };
}

export interface ListedOverride {
  language: string;
  word: string;
  stresses: readonly Stress[];
}

const inOrder = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);

export const overridesListed = (overrides: StressOverrides): ListedOverride[] =>
  Object.entries(overrides)
    .sort(([a], [b]) => inOrder(a, b))
    .flatMap(([language, words]) =>
      Object.entries(words)
        .sort(([a], [b]) => inOrder(a, b))
        .flatMap(([word, digits]) => {
          const answer = stressesOfDigits(YOUR_MARK, digits);
          return isKnown(answer) ? [{ language, word, stresses: answer.stresses }] : [];
        }),
    );
