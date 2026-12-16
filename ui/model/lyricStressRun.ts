import type { ProjectView, TrackId } from "../bridge";
import type { Finding } from "./findings";
import {
  candidateWords,
  lyricStressCheck,
  startingIn,
  stressCheckTold,
  sungSyllables,
  wordsJoined,
  wordsLinedUp,
  type Meter,
  type SungSyllable,
  type SungWord,
} from "./lyricStress";
import type { Checked } from "./toolRequests";
import { isKnown, LANGUAGES, type Language, type StressAnswer, type StressSource } from "./wordStress/port";

export const WHOLE_TRACK = 0;

export interface StressCheckAsked {
  track: string;
  startBar: number;
  endBar: number;
  language: Language;
  words: string;
}

export interface StressChecked {
  told: string;
  trackId: TrackId;
  findings: Finding[];
}

const refused = (why: string) => ({ refusal: `INVALID_INPUT: ${why}` });

const isBar = (value: unknown): value is number => typeof value === "number" && Number.isInteger(value) && value >= WHOLE_TRACK;

const isLanguage = (value: unknown): value is Language => LANGUAGES.some((language) => language === value);

export function stressCheckAsked(input: unknown): Checked<StressCheckAsked> {
  const { track, start_bar: startBar, end_bar: endBar, language, words } = (input ?? {}) as Record<string, unknown>;
  if (typeof track !== "string" || track.trim() === "") return refused("track must name the track to check, exactly as listed.");
  if (!isBar(startBar) || !isBar(endBar)) return refused("start_bar and end_bar must be bars counted from 1, or both 0 for the whole track.");
  if ((startBar === WHOLE_TRACK) !== (endBar === WHOLE_TRACK)) return refused("give both start_bar and end_bar, or 0 for both to check the whole track.");
  if (endBar < startBar) return refused("end_bar must not come before start_bar.");
  if (!isLanguage(language)) return refused(`language must be one of: ${LANGUAGES.join(", ")}.`);
  if (typeof words !== "string") return refused('words must be the words sung, as written, or "".');
  return { request: { track, startBar, endBar, language, words } };
}

export interface StressCheckPlan {
  trackId: TrackId;
  syllables: SungSyllable[];
  meter: Meter;
  where: string;
}

const meterOf = (project: ProjectView): Meter => ({ ticksPerBeat: project.ticksPerBeat, ticksPerBar: project.ticksPerBar, beatsPerBar: project.timeSignature.numerator });

function barsAsked(asked: StressCheckAsked, lengthBars: number): { startBar: number; endBar: number } {
  if (asked.startBar === WHOLE_TRACK) return { startBar: 1, endBar: lengthBars };
  return { startBar: asked.startBar, endBar: Math.min(asked.endBar, lengthBars) };
}

export function stressCheckPlan(project: ProjectView, asked: StressCheckAsked): Checked<StressCheckPlan> {
  const checked = project.tracks.find((track) => track.name === asked.track);
  if (!checked) return refused(`there is no track named ${asked.track}. Name a track exactly as listed.`);
  if (asked.startBar > project.lengthBars) return refused(`the song has ${project.lengthBars} bars, so bar ${asked.startBar} is past its end.`);
  const { startBar, endBar } = barsAsked(asked, project.lengthBars);
  const notes = project.notes.filter((note) => note.trackId === checked.id);
  const syllables = startingIn(sungSyllables(notes), (startBar - 1) * project.ticksPerBar, endBar * project.ticksPerBar);
  return { request: { trackId: checked.id, syllables, meter: meterOf(project), where: `on ${checked.name}, bars ${startBar} to ${endBar}` } };
}

export function wordsToAsk(plan: StressCheckPlan, asked: StressCheckAsked): Checked<{ words: SungWord[] } | { candidates: string[] }> {
  if (asked.words.trim() !== "") {
    const linedUp = wordsLinedUp(plan.syllables, asked.words, plan.meter);
    return "mismatch" in linedUp ? refused(`${linedUp.mismatch}. Give the words exactly as they are sung on these notes, or "" to let SAW find them.`) : { request: linedUp };
  }
  if (asked.language !== "en") return refused('for a language other than English, give the words as written in words, so SAW knows where each word starts.');
  return { request: { candidates: candidateWords(plan.syllables) } };
}

async function answersFor(keys: readonly string[], language: Language, source: StressSource): Promise<Map<string, StressAnswer>> {
  const unique = [...new Set(keys)];
  const answers = await Promise.all(unique.map((key) => source.stressOf(key, language)));
  return new Map(unique.map((key, at) => [key, answers[at]]));
}

const requested = <T>(checked: Checked<T>): T => {
  if ("refusal" in checked) throw new Error(checked.refusal);
  return checked.request;
};

export async function checkLyricStress(project: ProjectView, asked: StressCheckAsked, source: StressSource): Promise<StressChecked> {
  const plan = requested(stressCheckPlan(project, asked));
  if (plan.syllables.length === 0) return { told: `No sung syllables ${plan.where}: put words on the notes first.`, trackId: plan.trackId, findings: [] };
  const toAsk = requested(wordsToAsk(plan, asked));
  const keys = "words" in toAsk ? toAsk.words.map((word) => word.key) : toAsk.candidates;
  const answers = await answersFor(keys, asked.language, source);
  const words = "words" in toAsk ? toAsk.words : wordsJoined(plan.syllables, (key) => isKnown(answers.get(key)));
  const check = lyricStressCheck({ trackId: plan.trackId, words, answers, meter: plan.meter });
  return { told: stressCheckTold(check, plan.where), trackId: plan.trackId, findings: check.findings };
}
