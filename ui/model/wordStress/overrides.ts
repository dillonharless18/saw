import type { StressOverrides } from "../../bridge";
import { listedInWordOrder } from "./inWordOrder";
import { digitsAnswers, isSavedIn, keyToSave } from "./entryInForce";
import { isKnown, stressesOfDigits, type Stress, type StressAnswer, type StressBatch } from "./port";

export const YOUR_MARK = "your mark";

export const isYourMark = (answer: StressAnswer | undefined): boolean => isKnown(answer) && answer.source === YOUR_MARK;

export const NO_OVERRIDES: StressOverrides = {};

export const markKeyToSave = (overrides: StressOverrides, language: string, word: string): string => keyToSave("marks", isSavedIn(overrides[language]), word);

export function markInForce(overrides: StressOverrides, language: string, word: string): readonly Stress[] | null {
  const answer = digitsAnswers(YOUR_MARK, "marks", overrides[language] ?? {}, [word]).get(word);
  return isKnown(answer) ? answer.stresses : null;
}

export const overridesKey = (overrides: StressOverrides): string => JSON.stringify(overridesListed(overrides));

export function overridesOf(overrides: StressOverrides): StressBatch {
  return {
    name: "your marks",
    async stressesOf(words, language) {
      return digitsAnswers(YOUR_MARK, "marks", overrides[language] ?? {}, words);
    },
  };
}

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
