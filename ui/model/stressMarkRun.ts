import type { StressOverrides, SyllableSplits } from "../bridge";
import { invalidInput, isOneOf, type Checked } from "./toolRequests";
import { overridesListed } from "./wordStress/overrides";
import { isStressDigits, LANGUAGES, stressDigits, wordKey, type Language } from "./wordStress/port";
import { splitShown, splitsListed, splitTyped } from "./wordStress/splits";

export const MARK_ACTIONS = ["list", "set", "clear", "split", "from_notes"] as const;

export type MarkAsked =
  | { action: "list" }
  | { action: "set" | "clear"; language: Language; word: string; stresses: string }
  | { action: "split" | "from_notes"; language: Language; word: string; syllables: string };

export function markAsked(input: unknown): Checked<MarkAsked> {
  const { action, language, word, stresses, syllables } = (input ?? {}) as Record<string, unknown>;
  if (!isOneOf(MARK_ACTIONS, action)) return invalidInput(`action must be one of: ${MARK_ACTIONS.join(", ")}.`);
  if (action === "list") return { request: { action } };
  if (!isOneOf(LANGUAGES, language)) return invalidInput(`language must be one of: ${LANGUAGES.join(", ")}.`);
  const key = typeof word === "string" ? wordKey(word) : "";
  if (key === "" || /\s/.test(String(word).trim())) return invalidInput("word must be one word, as it is written.");
  if (action === "clear") return { request: { action, language, word: key, stresses: "" } };
  if (action === "from_notes") return { request: { action, language, word: key, syllables: "" } };
  if (action === "split") {
    const split = splitTyped(key, typeof syllables === "string" ? syllables : "");
    return "refused" in split ? invalidInput(`syllables must be ${split.refused}`) : { request: { action, language, word: key, syllables: split.syllables } };
  }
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

export function marksTold(overrides: StressOverrides, splits: SyllableSplits): string {
  const marks = overridesListed(overrides).map(({ language, word, stresses }) => `${language} "${word}": ${stressDigits(stresses)} (${syllablesWorded(stressDigits(stresses))})`);
  const typed = splitsListed(splits).map(({ language, word, syllables }) => `${language} "${word}": ${splitShown(syllables)}`);
  const marksLine = marks.length === 0 ? "The user has marked no word's stress in this project." : `The user's stress marks in this project:\n${marks.join("\n")}`;
  const splitsLine =
    typed.length === 0
      ? "Every word's syllables come from the notes it is sung on."
      : `Words whose syllables the user typed, used in place of the notes they are sung on:\n${typed.join("\n")}`;
  return `${marksLine}\n${splitsLine}`;
}

function doneTold(asked: Exclude<MarkAsked, { action: "list" }>): string {
  switch (asked.action) {
    case "set":
      return `Marked "${asked.word}" (${asked.language}) as ${asked.stresses}: ${syllablesWorded(asked.stresses)}.`;
    case "clear":
      return `"${asked.word}" (${asked.language}) has no mark now; the dictionaries judge it.`;
    case "split":
      return `"${asked.word}" (${asked.language}) has the syllables ${asked.syllables} now, in place of the notes it is sung on; a check says so where they don't match.`;
    case "from_notes":
      return `"${asked.word}" (${asked.language}) takes its syllables from the notes it is sung on now.`;
  }
}

export function markDoneTold(asked: MarkAsked, overrides: StressOverrides, splits: SyllableSplits): string {
  if (asked.action === "list") return marksTold(overrides, splits);
  return `${doneTold(asked)} The marks and mismatches of checks already run follow it in the piano roll.\n${marksTold(overrides, splits)}`;
}
