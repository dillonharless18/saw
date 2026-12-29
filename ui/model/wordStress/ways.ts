import type { WordWays } from "../../bridge";
import { wayOf, type Sounds, type Way } from "./cmudict";
import { listedInWordOrder } from "./inWordOrder";
import { entryInForce, isSavedIn, keyToSave } from "./entryInForce";
import { isKnown, known, STRESS_IN_WORDS, UNKNOWN, type StressAnswer, type StressBatch, type WordStress } from "./port";

export const CHOSEN_WAY = "the way you chose";

export const NO_WORD_WAYS: WordWays = {};

export const isChosenWay = (answer: StressAnswer | undefined): answer is WordStress & { said: Way } =>
  isKnown(answer) && answer.source === CHOSEN_WAY && answer.said !== undefined;

export function chosenSounds(ways: WordWays, language: string, word: string): Sounds | null {
  const found = entryInForce("ways", isSavedIn(ways[language]), word);
  return found === undefined ? null : ways[language][found];
}

export const wayKeyInForce = (ways: WordWays, language: string, word: string): string => keyToSave("ways", isSavedIn(ways[language]), word);

const chosenAnswer = (ways: WordWays, language: string, word: string): StressAnswer => {
  const sounds = chosenSounds(ways, language, word);
  const way = sounds === null ? null : wayOf(word, sounds);
  return way ? { ...known(CHOSEN_WAY, way.stresses), said: way } : UNKNOWN;
};

export function chosenWaysOf(ways: WordWays): StressBatch {
  return {
    name: "the ways you chose",
    async stressesOf(words, language) {
      return new Map([...new Set(words)].map((word) => [word, chosenAnswer(ways, language, word)]));
    },
  };
}

export interface ListedWay {
  language: string;
  word: string;
  way: Way;
}

export const waysListed = (ways: WordWays): ListedWay[] =>
  listedInWordOrder(ways, (language, word, sounds) => {
    const way = wayOf(word, sounds);
    return way ? [{ language, word, way }] : [];
  });

export function waysOffered(word: string, ways: readonly Way[], chosen: Sounds | null): readonly Way[] {
  if (chosen === null || ways.some((way) => way.sounds === chosen)) return ways;
  const kept = wayOf(word, chosen);
  return kept ? [...ways, kept] : ways;
}

const stressesWorded = (way: Way) => way.stresses.map((stress) => STRESS_IN_WORDS[stress]).join(", ");

export const wayNamed = (way: Way, among: readonly Way[]): string =>
  among.filter((other) => other.spelled === way.spelled).length > 1 ? `${way.spelled} (${stressesWorded(way)})` : way.spelled;

export const waysNumbered = (ways: readonly Way[]): string => ways.map((way, at) => `${at + 1} ${wayNamed(way, ways)}`).join(", ");
