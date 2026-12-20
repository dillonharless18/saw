import type { ToneReading } from "../bridge";
import { LENSES } from "./lenses";
import type { ModelRequest } from "./provider";
import { measuredLines, measuredSwingLine, type ToneChoices } from "./tone";
import type { AskClaude } from "./wordStress/claude";

export interface LensSuggestion {
  readonly lens: string;
  readonly others: readonly string[];
  readonly why: string;
}

export type LensAsked =
  | { readonly state: "none" }
  | { readonly state: "asking" }
  | { readonly state: "failed" }
  | { readonly state: "suggested"; readonly suggestion: LensSuggestion };

export const NO_LENS_ASKED: LensAsked = { state: "none" };
export const ASKING_FOR_A_LENS: LensAsked = { state: "asking" };
const LENS_NOT_SUGGESTED: LensAsked = { state: "failed" };

const OTHERS_AT_MOST = 2;
const WHY_AT_MOST = 200;
const TEMPO_WITH_NONE_READ = 120;

export const LENS_SYSTEM =
  "You pick a genre lens for a songwriting app from measurements of example songs the user chose; you never hear them. " +
  "Answer with one JSON object and nothing else: " +
  '{"lenses": [up to three lens ids from the list, the best fit first], "why": "one short sentence on the first, from the numbers"}.';

const lensList = (): string => LENSES.map(({ id, name }) => `${id}: ${name}`).join("\n");

const tempoForDrums = (reading: ToneReading): number => reading.tempo[reading.tempoSelected ?? 0]?.bpm ?? TEMPO_WITH_NONE_READ;

export function lensSuggestionRequest(reading: ToneReading): ModelRequest {
  const tone = measuredLines(reading, tempoForDrums(reading), measuredSwingLine(reading)).join("\n");
  return {
    system: LENS_SYSTEM,
    messages: [{ role: "user", text: `<tone examples="${reading.examples}">\n${tone}\n</tone>\nLenses:\n${lensList()}` }],
    tools: [],
  };
}

function objectIn(text: string): Record<string, unknown> | null {
  const from = text.indexOf("{");
  const to = text.lastIndexOf("}");
  if (from < 0 || to < from) return null;
  try {
    const read: unknown = JSON.parse(text.slice(from, to + 1));
    return read !== null && typeof read === "object" && !Array.isArray(read) ? (read as Record<string, unknown>) : null;
  } catch {
    return null;
  }
}

const isLensId = (id: unknown): id is string => typeof id === "string" && LENSES.some((lens) => lens.id === id);

const whyOf = (why: unknown): string => (typeof why === "string" ? why.trim().slice(0, WHY_AT_MOST).trim() : "");

export function lensSuggested(text: string): LensSuggestion | null {
  const read = objectIn(text);
  if (read === null || !Array.isArray(read.lenses)) return null;
  const [lens, ...others] = [...new Set(read.lenses.filter(isLensId))];
  if (lens === undefined) return null;
  return { lens, others: others.slice(0, OTHERS_AT_MOST), why: whyOf(read.why) };
}

export async function suggestLens(ask: AskClaude | null, reading: ToneReading): Promise<LensAsked> {
  if (ask === null) return NO_LENS_ASKED;
  try {
    const turn = await ask(lensSuggestionRequest(reading));
    const suggestion = turn?.stop === "end" ? lensSuggested(turn.text) : null;
    return suggestion === null ? LENS_NOT_SUGGESTED : { state: "suggested", suggestion };
  } catch {
    return LENS_NOT_SUGGESTED;
  }
}

export const lensFromClaude = (asked: LensAsked): ToneChoices["lens"] =>
  asked.state === "suggested" ? { ticked: true, id: asked.suggestion.lens } : { ticked: false, id: null };

export const lensesBeside = (asked: LensAsked): readonly string[] =>
  asked.state === "suggested" ? [asked.suggestion.lens, ...asked.suggestion.others] : [];
