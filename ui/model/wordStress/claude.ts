import type { ModelRequest, ModelTurn } from "../provider";
import { known, UNKNOWN, type Language, type Stress, type StressAnswer, type StressAnswers, type StressBatch } from "./port";

export const CLAUDE = "Claude";

export type AskClaude = (request: ModelRequest) => Promise<ModelTurn | null>;

export interface KeptStresses {
  read(language: Language): Promise<Record<string, string>>;
  keep(language: Language, stresses: Record<string, string>): Promise<unknown>;
}

const LANGUAGE_NAMES: Record<Language, string> = { en: "English", es: "Spanish" };

const DIGITS: Record<string, Stress> = { "1": "primary", "2": "secondary", "0": "unstressed" };
const DIGIT_OF: Record<Stress, string> = { primary: "1", secondary: "2", unstressed: "0" };
const STRESS_DIGITS = /^[012]{1,16}$/;

export const STRESS_SYSTEM =
  "You give the stress of words as they are said, for a songwriting app that checks lyrics against music. " +
  "Answer with one JSON object and nothing else. Map each word, exactly as given, to a string of digits, one digit per " +
  "syllable in order: 1 for the main stress, 2 for a secondary stress, 0 for unstressed. A one-syllable word is 1, or 0 " +
  'when it is a weak word said unstressed in a sentence, such as an article. Map a word you cannot tell to "?".';

export const stressRequest = (words: readonly string[], language: Language): ModelRequest => ({
  system: STRESS_SYSTEM,
  messages: [{ role: "user", text: `Language: ${LANGUAGE_NAMES[language]}.\nWords: ${JSON.stringify(words)}` }],
  tools: [],
});

export const stressDigits = (stresses: readonly Stress[]): string => stresses.map((stress) => DIGIT_OF[stress]).join("");

const stressesOfDigits = (digits: unknown): StressAnswer =>
  typeof digits === "string" && STRESS_DIGITS.test(digits) ? known(CLAUDE, [...digits].map((digit) => DIGITS[digit])) : UNKNOWN;

function objectIn(text: string): Record<string, unknown> {
  const from = text.indexOf("{");
  const to = text.lastIndexOf("}");
  if (from < 0 || to < from) return {};
  try {
    const read: unknown = JSON.parse(text.slice(from, to + 1));
    return read !== null && typeof read === "object" && !Array.isArray(read) ? (read as Record<string, unknown>) : {};
  } catch {
    return {};
  }
}

const answersFrom = (digitsByWord: Record<string, unknown>, words: readonly string[]): Map<string, StressAnswer> =>
  new Map(words.map((word) => [word, Object.hasOwn(digitsByWord, word) ? stressesOfDigits(digitsByWord[word]) : UNKNOWN]));

export const stressesAnswered = (text: string, words: readonly string[]): Map<string, StressAnswer> => answersFrom(objectIn(text), words);

const digitsOfKnown = (answers: ReadonlyMap<string, StressAnswer>): Record<string, string> =>
  Object.fromEntries([...answers].flatMap(([word, answer]) => (answer === UNKNOWN ? [] : [[word, stressDigits(answer.stresses)]])));

const NOTHING_KEPT: Record<string, string> = {};

async function answeredByClaude(ask: AskClaude, words: readonly string[], language: Language): Promise<Map<string, StressAnswer>> {
  if (words.length === 0) return new Map();
  try {
    const turn = await ask(stressRequest(words, language));
    return turn?.stop === "end" ? stressesAnswered(turn.text, words) : new Map();
  } catch {
    return new Map();
  }
}

export function claudeStresses(ask: AskClaude, kept: KeptStresses): StressBatch {
  return {
    name: CLAUDE,
    async stressesOf(words, language): Promise<StressAnswers> {
      const unique = [...new Set(words)];
      const fromKept = answersFrom(await kept.read(language).catch(() => NOTHING_KEPT), unique);
      const toAsk = unique.filter((word) => fromKept.get(word) === UNKNOWN);
      const fromClaude = await answeredByClaude(ask, toAsk, language);
      const answered = digitsOfKnown(fromClaude);
      if (Object.keys(answered).length > 0) await kept.keep(language, answered).catch(() => undefined);
      return new Map(unique.map((word) => [word, fromClaude.get(word) ?? fromKept.get(word) ?? UNKNOWN]));
    },
  };
}
