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
import { invalidInput, isOneOf, requested, type Checked } from "./toolRequests";
import { LANGUAGES, type Language, type StressAnswers, type StressBatch } from "./wordStress/port";
import { NO_SPLITS, splitsIn, type Splits } from "./wordStress/splits";
import { NO_PLACES_MARKED, placesOn, type PlacesMarked } from "./wordStress/places";

export interface StressCheckAsked extends Bars {
  language: Language;
  words: string;
}

export interface StressChecked {
  told: string;
  trackId: TrackId;
  findings: Finding[];
  words: readonly SungWord[];
  answers: StressAnswers;
  splits: Splits;
  places: PlacesMarked;
  choices: readonly string[];
}

const STRESS_BAR_REFUSALS: BarRefusals = {
  unnamedTrack: "track must name the track to check, exactly as listed.",
  onlyOneBar: "give both start_bar and end_bar, or 0 for both to check the whole track.",
};

export function stressCheckAsked(input: unknown): Checked<StressCheckAsked> {
  const bars = barRangeAsked(input, STRESS_BAR_REFUSALS);
  if ("refusal" in bars) return bars;
  const { language, words } = (input ?? {}) as Record<string, unknown>;
  if (!isOneOf(LANGUAGES, language)) return invalidInput(`language must be one of: ${LANGUAGES.join(", ")}.`);
  if (typeof words !== "string" || words.trim() === "") return invalidInput("words must be the words sung on these notes, as written, in order.");
  return { request: { ...bars.request, language, words } };
}

export interface StressCheckPlan {
  trackId: TrackId;
  trackName: string;
  syllables: SungSyllable[];
  meter: Meter;
  where: string;
}

export const meterOf = (project: Pick<ProjectView, "ticksPerBeat" | "ticksPerBar" | "timeSignature">): Meter => ({ ticksPerBeat: project.ticksPerBeat, ticksPerBar: project.ticksPerBar, beatsPerBar: project.timeSignature.numerator });

export function stressCheckPlan(project: ProjectView, asked: StressCheckAsked): Checked<StressCheckPlan> {
  const span = barSpanIn(project, asked);
  if ("refusal" in span) return span;
  const { track, startBar, endBar, fromTick, toTick } = span.request;
  const notes = project.notes.filter((note) => note.trackId === track.id);
  const syllables = startingIn(sungSyllables(notes), fromTick, toTick);
  return { request: { trackId: track.id, trackName: track.name, syllables, meter: meterOf(project), where: `on ${track.name}, bars ${startBar} to ${endBar}` } };
}

export function wordsToAsk(plan: StressCheckPlan, asked: StressCheckAsked): Checked<SungWord[]> {
  const linedUp = wordsLinedUp(plan.syllables, asked.words, plan.meter);
  return "mismatch" in linedUp ? invalidInput(`${linedUp.mismatch}. Give the words exactly as they are sung on these notes.`) : { request: linedUp.words };
}

export async function checkLyricStress(project: ProjectView, asked: StressCheckAsked, source: StressBatch): Promise<StressChecked> {
  const plan = requested(stressCheckPlan(project, asked));
  if (plan.syllables.length === 0) return { told: `No sung syllables ${plan.where}: put words on the notes first.`, trackId: plan.trackId, findings: [], words: [], answers: new Map(), splits: NO_SPLITS, places: NO_PLACES_MARKED, choices: [] };
  const words = requested(wordsToAsk(plan, asked));
  const answers = await source.stressesOf(words.map((word) => word.key), asked.language);
  const splits = splitsIn(project.syllableSplits, asked.language);
  const places = placesOn(project.placeStresses, plan.trackId, asked.language);
  const check = lyricStressCheck({ trackId: plan.trackId, words, answers, splits, places, meter: plan.meter });
  return { told: stressCheckTold(check, plan.where, plan.trackName), trackId: plan.trackId, findings: check.findings, words, answers, splits, places, choices: [...check.choices, ...check.chosen].map(({ word }) => word) };
}
