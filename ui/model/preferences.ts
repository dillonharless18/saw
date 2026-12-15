import type { Preference } from "../bridge";
import type { Checked } from "./toolRequests";

export const MOST_FACT_CHARACTERS = 200;

export const MOST_SENT_CHARACTERS = 2_000;

export interface FactsSent {
  sent: readonly Preference[];
  leftOut: number;
}

export function factsSent(kept: readonly Preference[], cap: number = MOST_SENT_CHARACTERS): FactsSent {
  let room = cap;
  let first = kept.length;
  while (first > 0 && kept[first - 1].text.length <= room) {
    room -= kept[first - 1].text.length;
    first -= 1;
  }
  return { sent: kept.slice(first), leftOut: first };
}

const quoted = (text: string) => JSON.stringify(text).replace(/</g, "\\u003c").replace(/>/g, "\\u003e");

const leftOutLine = (leftOut: number) =>
  leftOut === 0 ? [] : [`(${leftOut} older ${leftOut === 1 ? "preference is" : "preferences are"} kept but not sent: the list is longer than you are given.)`];

export function preferencesBlock({ sent, leftOut }: FactsSent): string {
  const lines = sent.map(({ text, added }) => `- ${added}: ${quoted(text)}`);
  return ["<preferences>", ...(lines.length > 0 ? lines : ["(none yet)"]), ...leftOutLine(leftOut), "</preferences>"].join("\n");
}

const twoDigits = (value: number) => String(value).padStart(2, "0");

export const dateOf = (when: Date) => `${when.getFullYear()}-${twoDigits(when.getMonth() + 1)}-${twoDigits(when.getDate())}`;

const factRefused = (why: string): Checked<string> => ({ refusal: `INVALID_INPUT: ${why}` });

export function factAsked(input: unknown): Checked<string> {
  const fact = (input as { fact?: unknown } | null)?.fact;
  if (typeof fact !== "string" || fact.trim() === "") return factRefused("fact must be the preference, in a few words.");
  const said = fact.trim();
  if (said.length > MOST_FACT_CHARACTERS) return factRefused(`fact is ${said.length} characters; keep it to ${MOST_FACT_CHARACTERS} at most, one short fact.`);
  return { request: said };
}
