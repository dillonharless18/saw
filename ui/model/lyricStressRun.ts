import type { ProjectView, TrackId } from "../bridge";
import { barRangeAsked, barSpanIn, type BarRefusals, type Bars } from "./barRange";
import type { Finding } from "./findings";
import {
  lyricStressCheck,
  startingIn,
  stressCheckTold,
  sungSyllables,
  wordsLinedUp,
  type Meter,
  type SungSyllable,
  type SungWord,
} from "./lyricStress";
import { invalidInput, requested, type Checked } from "./toolRequests";
import { LANGUAGES, type Language, type StressAnswer, type StressSource } from "./wordStress/port";

export interface StressCheckAsked extends Bars {
  language: Language;
  words: string;
}

export interface StressChecked {
  told: string;
  trackId: TrackId;
  findings: Finding[];
}

const STRESS_BAR_REFUSALS: BarRefusals = {
  unnamedTrack: "track must name the track to check, exactly as listed.",
  onlyOneBar: "give both start_bar and end_bar, or 0 for both to check the whole track.",
};

const isLanguage = (value: unknown): value is Language => LANGUAGES.some((language) => language === value);

export function stressCheckAsked(input: unknown): Checked<StressCheckAsked> {
  const bars = barRangeAsked(input, STRESS_BAR_REFUSALS);
  if ("refusal" in bars) return bars;
  const { language, words } = (input ?? {}) as Record<string, unknown>;
  if (!isLanguage(language)) return invalidInput(`language must be one of: ${LANGUAGES.join(", ")}.`);
  if (typeof words !== "string" || words.trim() === "") return invalidInput("words must be the words sung on these notes, as written, in order.");
  return { request: { ...bars.request, language, words } };
}

export interface StressCheckPlan {
  trackId: TrackId;
  syllables: SungSyllable[];
  meter: Meter;
  where: string;
}

export const meterOf = (project: ProjectView): Meter => ({ ticksPerBeat: project.ticksPerBeat, ticksPerBar: project.ticksPerBar, beatsPerBar: project.timeSignature.numerator });

export function stressCheckPlan(project: ProjectView, asked: StressCheckAsked): Checked<StressCheckPlan> {
  const span = barSpanIn(project, asked);
  if ("refusal" in span) return span;
  const { track, startBar, endBar, fromTick, toTick } = span.request;
  const notes = project.notes.filter((note) => note.trackId === track.id);
  const syllables = startingIn(sungSyllables(notes), fromTick, toTick);
  return { request: { trackId: track.id, syllables, meter: meterOf(project), where: `on ${track.name}, bars ${startBar} to ${endBar}` } };
}

export function wordsToAsk(plan: StressCheckPlan, asked: StressCheckAsked): Checked<SungWord[]> {
  const linedUp = wordsLinedUp(plan.syllables, asked.words, plan.meter);
  return "mismatch" in linedUp ? invalidInput(`${linedUp.mismatch}. Give the words exactly as they are sung on these notes.`) : { request: linedUp.words };
}

async function answersFor(keys: readonly string[], language: Language, source: StressSource): Promise<Map<string, StressAnswer>> {
  const unique = [...new Set(keys)];
  const answers = await Promise.all(unique.map((key) => source.stressOf(key, language)));
  return new Map(unique.map((key, at) => [key, answers[at]]));
}

export async function checkLyricStress(project: ProjectView, asked: StressCheckAsked, source: StressSource): Promise<StressChecked> {
  const plan = requested(stressCheckPlan(project, asked));
  if (plan.syllables.length === 0) return { told: `No sung syllables ${plan.where}: put words on the notes first.`, trackId: plan.trackId, findings: [] };
  const words = requested(wordsToAsk(plan, asked));
  const answers = await answersFor(words.map((word) => word.key), asked.language, source);
  const check = lyricStressCheck({ trackId: plan.trackId, words, answers, meter: plan.meter });
  return { told: stressCheckTold(check, plan.where), trackId: plan.trackId, findings: check.findings };
}
