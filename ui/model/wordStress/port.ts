export const LANGUAGES = ["en", "es"] as const;

export type Language = (typeof LANGUAGES)[number];

export const LANGUAGE_NAMES: Readonly<Record<Language, string>> = { en: "English", es: "Spanish" };

export type Stress = "primary" | "secondary" | "unstressed";

export const STRESS_IN_WORDS: Readonly<Record<Stress, string>> = { primary: "strong", secondary: "a bit hard", unstressed: "weak" };

export interface WordStress {
  stresses: readonly Stress[];
  source: string;
  ways?: readonly Way[];
  said?: Way;
}

export interface Way {
  sounds: string;
  stresses: readonly Stress[];
  spelled: string;
}

export const UNKNOWN = "unknown";

export type StressAnswer = WordStress | typeof UNKNOWN;

export interface StressSource {
  name: string;
  stressOf(word: string, language: Language): Promise<StressAnswer>;
}

export type StressAnswers = ReadonlyMap<string, StressAnswer>;

export interface StressBatch {
  name: string;
  stressesOf(words: readonly string[], language: Language): Promise<StressAnswers>;
}

export const isKnown = (answer: StressAnswer | undefined): answer is WordStress => answer !== undefined && answer !== UNKNOWN;

export const lettersKept = (typed: string): string =>
  typed
    .toLowerCase()
    .replace(/[’‘]/g, "'")
    .replace(/[^\p{L}\p{N}']/gu, "");

export const withoutEndApostrophes = (key: string): string => key.replace(/^'+|'+$/g, "");

const withOneEndApostrophe = (key: string): string => key.replace(/^'+/, "'").replace(/'+$/, "'");

export const bareWordKey = (word: string): string => withoutEndApostrophes(lettersKept(word));

const isQuoted = (kept: string): boolean => kept.length > 1 && kept.startsWith("'") && kept.endsWith("'");

export function wordKey(word: string): string {
  const kept = lettersKept(word);
  const bare = withoutEndApostrophes(kept);
  return bare === "" || isQuoted(kept) ? bare : withOneEndApostrophe(kept);
}

export const keysTried = (key: string): string[] => [...new Set([key, withoutEndApostrophes(key)])];

export const keyFoundIn = (entries: Readonly<Record<string, unknown>>, key: string): string | undefined => keysTried(key).find((tried) => Object.hasOwn(entries, tried));

export const spelledAlike = (one: string, other: string): boolean => withoutEndApostrophes(one) === withoutEndApostrophes(other);

export function oneWordKey(word: unknown): string | null {
  if (typeof word !== "string") return null;
  const key = wordKey(word);
  return key === "" || /\s/.test(word.trim()) ? null : key;
}

export const keyInForce = (entries: Readonly<Record<string, unknown>> | undefined, key: string): string => keyFoundIn(entries ?? {}, key) ?? key;

export const known = (source: string, stresses: readonly Stress[]): WordStress => ({ stresses, source });

const STRESS_OF_DIGIT: Readonly<Record<string, Stress>> = { "1": "primary", "2": "secondary", "0": "unstressed" };
const DIGIT_OF_STRESS: Readonly<Record<Stress, string>> = { primary: "1", secondary: "2", unstressed: "0" };
const STRESS_DIGITS = /^[012]{1,16}$/;

export const stressDigits = (stresses: readonly Stress[]): string => stresses.map((stress) => DIGIT_OF_STRESS[stress]).join("");

export const isStressDigits = (digits: unknown): digits is string => typeof digits === "string" && STRESS_DIGITS.test(digits);

export const stressesOfDigits = (source: string, digits: unknown): StressAnswer =>
  isStressDigits(digits) ? known(source, [...digits].map((digit) => STRESS_OF_DIGIT[digit])) : UNKNOWN;

export function digitsAnswers(source: string, digitsByWord: Readonly<Record<string, string>>, words: readonly string[]): StressAnswers {
  return new Map(
    [...new Set(words)].map((word) => {
      const found = keyFoundIn(digitsByWord, word);
      return [word, found === undefined ? UNKNOWN : stressesOfDigits(source, digitsByWord[found])];
    }),
  );
}

export function chainOf(sources: readonly StressSource[]): StressSource {
  return {
    name: sources.map((source) => source.name).join(", then "),
    async stressOf(word, language) {
      for (const source of sources) {
        const answer = await source.stressOf(word, language);
        if (isKnown(answer)) return answer;
      }
      return UNKNOWN;
    },
  };
}

export function askedOneByOne(source: StressSource): StressBatch {
  return {
    name: source.name,
    async stressesOf(words, language) {
      const unique = [...new Set(words)];
      const answers = await Promise.all(unique.map((word) => source.stressOf(word, language)));
      return new Map(unique.map((word, at) => [word, answers[at]]));
    },
  };
}

export function thenAskingTheRest(first: StressBatch, rest: StressBatch): StressBatch {
  return {
    name: `${first.name}, then ${rest.name}`,
    async stressesOf(words, language) {
      const firstAnswers = await first.stressesOf(words, language);
      const unknown = [...new Set(words)].filter((word) => !isKnown(firstAnswers.get(word)));
      if (unknown.length === 0) return firstAnswers;
      const restAnswers = await rest.stressesOf(unknown, language);
      return new Map([...firstAnswers, ...restAnswers]);
    },
  };
}
