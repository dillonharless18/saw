import { isStressListTrouble, type StressListTrouble } from "../../bridge";
import type { ListSeen } from "./listHealth";
import { jsonObjectIn } from "../jsonObjectIn";
import type { ModelRequest, ModelTurn } from "../provider";
import { LANGUAGE_NAMES, stressDigits, stressesOfDigits, UNKNOWN, type Language, type StressAnswer, type StressAnswers, type StressBatch } from "./port";

export const CLAUDE = "Claude";

export type AskClaude = (request: ModelRequest) => Promise<ModelTurn | null>;

export interface KeptStresses {
  read(language: Language): Promise<Record<string, string>>;
  keep(language: Language, stresses: Record<string, string>): Promise<void>;
}

export type ListChecked = (seen: ListSeen) => void;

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

const objectIn = (text: string): Record<string, unknown> => jsonObjectIn(text) ?? {};

const answersFrom = (digitsByWord: Record<string, unknown>, words: readonly string[]): Map<string, StressAnswer> =>
  new Map(words.map((word) => [word, Object.hasOwn(digitsByWord, word) ? stressesOfDigits(CLAUDE, digitsByWord[word]) : UNKNOWN]));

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

type Went = "well" | "wrong" | StressListTrouble;

interface Tried<T> {
  got: T;
  went: Went;
}

const tried = <T>(work: Promise<T>, otherwise: T): Promise<Tried<T>> =>
  work.then(
    (got): Tried<T> => ({ got, went: "well" }),
    (error: unknown): Tried<T> => ({ got: otherwise, went: isStressListTrouble(error) ? error : "wrong" }),
  );

const troubleIn = (went: Went | null): StressListTrouble | null => (went !== null && typeof went === "object" ? went : null);

export const seenOfTheList = (read: Went, keep: Went | null): ListSeen | null => {
  const trouble = troubleIn(read) ?? troubleIn(keep);
  if (trouble !== null) return trouble;
  if (read === "wrong" || keep === "wrong") return null;
  return keep === null ? "read" : "kept";
};

const LIST_NOT_WATCHED: ListChecked = () => undefined;

export function claudeStresses(ask: AskClaude, kept: KeptStresses, listChecked: ListChecked = LIST_NOT_WATCHED): StressBatch {
  return {
    name: CLAUDE,
    async stressesOf(words, language): Promise<StressAnswers> {
      const unique = [...new Set(words)];
      const read = await tried(kept.read(language), NOTHING_KEPT);
      const fromKept = answersFrom(read.got, unique);
      const toAsk = unique.filter((word) => fromKept.get(word) === UNKNOWN);
      const fromClaude = await answeredByClaude(ask, toAsk, language);
      const answered = digitsOfKnown(fromClaude);
      const keeping = Object.keys(answered).length > 0 ? await tried(kept.keep(language, answered), undefined) : null;
      const seen = seenOfTheList(read.went, keeping?.went ?? null);
      if (seen !== null) listChecked(seen);
      return new Map(unique.map((word) => [word, fromClaude.get(word) ?? fromKept.get(word) ?? UNKNOWN]));
    },
  };
}
