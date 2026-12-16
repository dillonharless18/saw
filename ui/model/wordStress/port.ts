export const LANGUAGES = ["en", "es"] as const;

export type Language = (typeof LANGUAGES)[number];

export type Stress = "primary" | "secondary" | "unstressed";

export interface WordStress {
  stresses: readonly Stress[];
  source: string;
}

export const UNKNOWN = "unknown";

export type StressAnswer = WordStress | typeof UNKNOWN;

export interface StressSource {
  name: string;
  stressOf(word: string, language: Language): Promise<StressAnswer>;
}

export const isKnown = (answer: StressAnswer | undefined): answer is WordStress => answer !== undefined && answer !== UNKNOWN;

export const wordKey = (word: string): string =>
  word
    .toLowerCase()
    .replace(/[’‘]/g, "'")
    .replace(/[^\p{L}\p{N}']/gu, "")
    .replace(/^'+|'+$/g, "");

export const known = (source: string, stresses: readonly Stress[]): WordStress => ({ stresses, source });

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
