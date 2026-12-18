import type { StressOverrides } from "../bridge";
import { invalidInput, isOneOf, type Checked } from "./toolRequests";
import { overridesListed } from "./wordStress/overrides";
import { isStressDigits, LANGUAGES, stressDigits, wordKey, type Language } from "./wordStress/port";

export const MARK_ACTIONS = ["list", "set", "clear"] as const;

export type MarkAsked = { action: "list" } | { action: "set" | "clear"; language: Language; word: string; stresses: string };

export function markAsked(input: unknown): Checked<MarkAsked> {
  const { action, language, word, stresses } = (input ?? {}) as Record<string, unknown>;
  if (!isOneOf(MARK_ACTIONS, action)) return invalidInput(`action must be one of: ${MARK_ACTIONS.join(", ")}.`);
  if (action === "list") return { request: { action } };
  if (!isOneOf(LANGUAGES, language)) return invalidInput(`language must be one of: ${LANGUAGES.join(", ")}.`);
  const key = typeof word === "string" ? wordKey(word) : "";
  if (key === "" || /\s/.test(String(word).trim())) return invalidInput("word must be one word, as it is written.");
  if (action === "clear") return { request: { action, language, word: key, stresses: "" } };
  if (!isStressDigits(stresses))
    return invalidInput("stresses must be one digit per syllable as sung: 1 for the stressed syllable, 0 for a weak one, 2 for a secondary stress.");
  return { request: { action, language, word: key, stresses } };
}

const syllablesWorded = (digits: string) => {
  const strong = digits.indexOf("1");
  const count = `${digits.length} syllable${digits.length === 1 ? "" : "s"}`;
  return strong < 0 ? `${count}, none stressed` : `${count}, stressed on the ${ordinal(strong + 1)}`;
};

const ordinal = (n: number) => `${n}${n % 10 === 1 && n % 100 !== 11 ? "st" : n % 10 === 2 && n % 100 !== 12 ? "nd" : n % 10 === 3 && n % 100 !== 13 ? "rd" : "th"}`;

export function marksTold(overrides: StressOverrides): string {
  const listed = overridesListed(overrides).map(({ language, word, stresses }) => `${language} "${word}": ${stressDigits(stresses)} (${syllablesWorded(stressDigits(stresses))})`);
  return listed.length === 0 ? "The user has marked no word's stress in this project." : `The user's stress marks in this project:\n${listed.join("\n")}`;
}

export function markDoneTold(asked: MarkAsked, overrides: StressOverrides): string {
  if (asked.action === "list") return marksTold(overrides);
  const done =
    asked.action === "set"
      ? `Marked "${asked.word}" (${asked.language}) as ${asked.stresses}: ${syllablesWorded(asked.stresses)}.`
      : `"${asked.word}" (${asked.language}) has no mark now; the dictionaries judge it.`;
  return `${done} The marks and mismatches of checks already run follow it in the piano roll.\n${marksTold(overrides)}`;
}
