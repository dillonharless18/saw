import type { NoteView, ProjectView, TrackId } from "../../bridge";
import { pitchName } from "../../pianoRoll/noteText";
import { barRangeAsked, barSpanIn, type BarRefusals, type TrackBars } from "../barRange";
import { asChecked, type Finding } from "../findings";
import { MOST_FINDINGS_TOLD } from "../lyricStress";
import { meterOf } from "../lyricStressRun";
import { invalidInput, type Checked } from "../toolRequests";
import { rangesApply, voiceLeadingCheck, type VoiceLeadingFinding } from "./check";
import { LENS_DEFAULT, RULE_NAMES, RULE_SET_IDS, RULE_WHY, rulesFor, type RuleId, type RuleSetId, type RulesApplied } from "./rules";
import { voicesOf, type Voice } from "./voices";

export const VOICE_LEADING = "voice leading";

export interface VoiceLeadingAsked {
  tracks: string[];
  startBar: number;
  endBar: number;
  ruleSet: RuleSetId | typeof LENS_DEFAULT;
}

export interface VoiceLeadingChecked {
  told: string;
  trackIds: TrackId[];
  findings: Finding[];
}

const VOICE_LEADING_BAR_REFUSALS: BarRefusals = {
  unnamedTrack: "tracks must name the tracks to check, exactly as listed.",
  onlyOneBar: "give both start_bar and end_bar, or 0 for both to check the whole song.",
};

export const RULE_SET_CHOICES = [...RULE_SET_IDS, LENS_DEFAULT] as const;

const isRuleSetChoice = (value: unknown): value is VoiceLeadingAsked["ruleSet"] => RULE_SET_CHOICES.some((choice) => choice === value);

const isTrackList = (value: unknown): value is string[] => Array.isArray(value) && value.length > 0 && value.every((name) => typeof name === "string" && name.trim() !== "");

export function voiceLeadingAsked(input: unknown): Checked<VoiceLeadingAsked> {
  const { tracks, rule_set: ruleSet, ...bars } = (input ?? {}) as Record<string, unknown>;
  if (!isTrackList(tracks)) return invalidInput(VOICE_LEADING_BAR_REFUSALS.unnamedTrack);
  if (new Set(tracks).size !== tracks.length) return invalidInput("name each track once.");
  const range = barRangeAsked({ ...bars, track: tracks[0] }, VOICE_LEADING_BAR_REFUSALS);
  if ("refusal" in range) return range;
  if (!isRuleSetChoice(ruleSet)) return invalidInput(`rule_set must be one of: ${RULE_SET_IDS.join(", ")}, or "" for the lens's choice.`);
  return { request: { tracks, startBar: range.request.startBar, endBar: range.request.endBar, ruleSet } };
}

const listed = (items: readonly string[]) => (items.length < 2 ? items.join("") : `${items.slice(0, -1).join(", ")} and ${items.at(-1)}`);

const plural = (count: number, word: string) => `${count} ${word}${count === 1 ? "" : "s"}`;

function spansOf(project: ProjectView, asked: VoiceLeadingAsked): Checked<TrackBars[]> {
  const spans: TrackBars[] = [];
  for (const track of asked.tracks) {
    const span = barSpanIn(project, { track, startBar: asked.startBar, endBar: asked.endBar });
    if ("refusal" in span) return span;
    spans.push(span.request);
  }
  return { request: spans };
}

const notesIn = (project: ProjectView, { track, fromTick, toTick }: TrackBars): NoteView[] =>
  project.notes.filter((note) => note.trackId === track.id && note.startTick + note.durationTicks > fromTick && note.startTick < toTick);

const rulesSaid = ({ ruleSet, lensName, fromTheLens }: RulesApplied) => {
  if (!fromTheLens) return `by ${ruleSet.name} rules`;
  return lensName ? `by ${ruleSet.name} rules, the ${lensName} lens's choice` : `by ${ruleSet.name} rules, as no lens is picked`;
};

const rangeSaid = (voice: Voice) => {
  const pitches = voice.notes.map(({ note }) => note.pitch);
  return `${voice.name} ${pitchName(Math.min(...pitches))}–${pitchName(Math.max(...pitches))}`;
};

const findingSaid = ({ bar, beat, rule, voices, what }: VoiceLeadingFinding) => `bar ${bar} beat ${beat}, ${RULE_NAMES[rule]}, ${listed(voices)}: ${what}`;

function notesSaid(applied: RulesApplied, voices: readonly Voice[], project: ProjectView): string[] {
  const { scopes } = applied.rules;
  return [
    applied.setAside.length > 0 ? `The ${applied.lensName} lens sets aside ${listed(applied.setAside.map((rule) => RULE_NAMES[rule]))}, so they were not checked.` : "",
    Object.keys(scopes).length === 0 ? "No rule is left to check." : "",
    scopes.leading_tone && project.key === null ? "The project has no key, so the leading tone was not checked." : "",
    scopes.out_of_range && !rangesApply(voices) ? "Ranges are checked only in four parts." : "",
  ].filter((said) => said !== "");
}

function toldOf(found: readonly VoiceLeadingFinding[], voices: readonly Voice[], applied: RulesApplied, where: string, project: ProjectView): string {
  const count = found.length === 0 ? "no voice-leading faults" : plural(found.length, "finding");
  const rules = [...new Set(found.map(({ rule }) => rule))];
  return [
    `Checked ${plural(voices.length, "voice")} ${where}, ${rulesSaid(applied)}: ${count}.`,
    `Voices from the top, each lowest to highest note: ${voices.map(rangeSaid).join("; ")}.`,
    ...found.slice(0, MOST_FINDINGS_TOLD).map(findingSaid),
    ...(found.length > MOST_FINDINGS_TOLD ? [`and ${found.length - MOST_FINDINGS_TOLD} more`] : []),
    ...rules.map((rule: RuleId) => `Why ${RULE_NAMES[rule]}: ${RULE_WHY[rule]}.`),
    ...notesSaid(applied, voices, project),
  ].join("\n");
}

const asFindings = (found: VoiceLeadingFinding): Finding[] =>
  [...new Set(found.notes.map((note) => note.trackId))].map((trackId) => ({
    checker: VOICE_LEADING,
    trackId,
    notes: found.notes.filter((note) => note.trackId === trackId).map(asChecked),
    bar: found.bar,
    beat: found.beat,
    about: listed(found.voices),
    what: `${RULE_NAMES[found.rule]}: ${found.what}`,
    why: RULE_WHY[found.rule],
  }));

export function voiceLeadingChecked(project: ProjectView, asked: VoiceLeadingAsked): Checked<VoiceLeadingChecked> {
  const spans = spansOf(project, asked);
  if ("refusal" in spans) return spans;
  const [{ startBar, endBar, fromTick }] = spans.request;
  const trackIds = spans.request.map(({ track }) => track.id);
  const where = `on ${listed(asked.tracks)}, bars ${startBar} to ${endBar}`;
  const voices = voicesOf(spans.request.map((span) => ({ id: span.track.id, name: span.track.name, notes: notesIn(project, span) })));
  if (voices.length === 0) return { request: { told: `No notes ${where}.`, trackIds, findings: [] } };
  const applied = rulesFor(asked.ruleSet, project.lens);
  const found = voiceLeadingCheck({ voices, meter: meterOf(project), keyRoot: project.key?.root ?? null, rules: applied.rules }).filter(({ tick }) => tick >= fromTick);
  return { request: { told: toldOf(found, voices, applied, where, project), trackIds, findings: found.flatMap(asFindings) } };
}
