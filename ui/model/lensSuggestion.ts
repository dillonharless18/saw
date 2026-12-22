import type { LensBlend, ToneReading } from "../bridge";
import { jsonObjectIn } from "./jsonObjectIn";
import { LENSES } from "./lenses";
import type { ModelRequest } from "./provider";
import { savedListed, savedNamed } from "./savedLenses";
import { measuredLines, measuredSwingLine, type ToneChoices } from "./tone";
import { tonesSaved, type GroovePick } from "./toneGroove";
import type { AskClaude } from "./wordStress/claude";

export interface LensSuggestion {
  readonly lens: string;
  readonly others: readonly string[];
  readonly why: string;
  readonly groove: GroovePick | null;
}

export type LensAsked =
  | { readonly state: "none" }
  | { readonly state: "off" }
  | { readonly state: "asking" }
  | { readonly state: "failed" }
  | { readonly state: "suggested"; readonly suggestion: LensSuggestion };

export const NO_LENS_ASKED: LensAsked = { state: "none" };
export const ASKING_FOR_A_LENS: LensAsked = { state: "asking" };
export const CLAUDE_OFF: LensAsked = { state: "off" };
const LENS_NOT_SUGGESTED: LensAsked = { state: "failed" };

const OTHERS_AT_MOST = 2;
const WHY_AT_MOST = 200;
const TEMPO_WITH_NONE_READ = 120;

export const LENS_SYSTEM =
  "You pick a genre lens for a songwriting app from measurements of example songs the user chose; you never hear them. " +
  "Answer with one JSON object and nothing else: " +
  '{"lenses": [up to three lens ids or saved lens names, the best fit first], "why": "one short sentence on the first, from the numbers", ' +
  '"groove": "the lens id whose Groove & drums best fits the tempo, swing and drums, else \"\"", "grooveWhy": "one short sentence on it, from the numbers"}.';

const lensList = (): string => LENSES.map(({ id, name }) => `${id}: ${name}`).join("\n");

const grooveList = (): string =>
  `Lenses with a Groove & drums part: ${LENSES.filter((lens) => lens.parts.some((part) => part.kind === "groove")).map((lens) => lens.id).join(", ")}.`;

const savedList = (saved: readonly LensBlend[]): string[] => {
  const offered = tonesSaved(saved);
  return offered.length === 0 ? [] : [savedListed(offered)];
};

const tempoForDrums = (reading: ToneReading): number => reading.tempo[reading.tempoSelected ?? 0]?.bpm ?? TEMPO_WITH_NONE_READ;

export function lensSuggestionRequest(reading: ToneReading, saved: readonly LensBlend[] = []): ModelRequest {
  const tone = measuredLines(reading, tempoForDrums(reading), measuredSwingLine(reading)).join("\n");
  return {
    system: LENS_SYSTEM,
    messages: [{ role: "user", text: [`<tone examples="${reading.examples}">`, tone, "</tone>", "Lenses:", lensList(), ...savedList(saved), grooveList()].join("\n") }],
    tools: [],
  };
}

const isLensId = (id: unknown): id is string => typeof id === "string" && LENSES.some((lens) => lens.id === id);

const offeredAs = (id: unknown, saved: readonly LensBlend[]): string[] => {
  if (isLensId(id)) return [id];
  const named = typeof id === "string" ? savedNamed(tonesSaved(saved), id) : undefined;
  return named === undefined ? [] : [named.name];
};

const whyOf = (why: unknown): string => (typeof why === "string" ? why.trim().slice(0, WHY_AT_MOST).trim() : "");

const grooveOf = (lens: unknown, why: unknown): GroovePick | null => (isLensId(lens) ? { lens, why: whyOf(why) } : null);

export function lensSuggested(text: string, saved: readonly LensBlend[] = []): LensSuggestion | null {
  const read = jsonObjectIn(text);
  if (read === null || !Array.isArray(read.lenses)) return null;
  const [lens, ...others] = [...new Set(read.lenses.flatMap((id) => offeredAs(id, saved)))];
  if (lens === undefined) return null;
  return { lens, others: others.slice(0, OTHERS_AT_MOST), why: whyOf(read.why), groove: grooveOf(read.groove, read.grooveWhy) };
}

export async function suggestLens(ask: AskClaude | null, reading: ToneReading, saved: readonly LensBlend[] = []): Promise<LensAsked> {
  if (ask === null) return CLAUDE_OFF;
  try {
    const turn = await ask(lensSuggestionRequest(reading, saved));
    const suggestion = turn?.stop === "end" ? lensSuggested(turn.text, saved) : null;
    return suggestion === null ? LENS_NOT_SUGGESTED : { state: "suggested", suggestion };
  } catch {
    return LENS_NOT_SUGGESTED;
  }
}

export const lensFromClaude = (asked: LensAsked): ToneChoices["lens"] =>
  asked.state === "suggested" ? { ticked: true, id: asked.suggestion.lens } : { ticked: false, id: null };

export const grooveFromClaude = (asked: LensAsked): GroovePick | null => (asked.state === "suggested" ? asked.suggestion.groove : null);

export const lensesBeside = (asked: LensAsked): readonly string[] =>
  asked.state === "suggested" ? [asked.suggestion.lens, ...asked.suggestion.others] : [];
