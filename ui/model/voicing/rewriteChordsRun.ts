import type { NotesWrite, NoteView, ProjectView } from "../../bridge";
import { pitchName, positionText, type Meter } from "../../pianoRoll/noteText";
import { barSpanIn, type Bars, type TrackBars } from "../barRange";
import { plural } from "../toldWords";
import { invalidInput, isOneOf, type Checked } from "../toolRequests";
import { chordName, fourTones, toneClassesOf, type Chord } from "./chords";
import { isKeyAsked, KEY_REFUSAL, keyOf } from "./keys";
import type { Pitch } from "./pitches";
import { appliedDominants, barryHarrisUnder, coltraneChanges, diminishedUnder, gospelTurnaround, negativeHarmony, sixthOf, sixthOfKey, stepDownInto, tritoneSub, type Key, type Rewrite } from "./rewrites";
import { noteLine } from "../noteLines";
import { barsAsked, byPitch, capped, chordsHeard, endOf, eventName, keptLines, meterOf, noChordsOn, noVoicingFits, type ChordEvent } from "./voiceChordsRun";
import { ANY_VOICING, voicingAfter } from "./voiceLead";

export const METHODS = ["tritone_sub", "negative_harmony", "coltrane_changes", "barry_harris_chords", "barry_harris_melody", "applied_dominants", "gospel_turnaround"] as const;
export type Method = (typeof METHODS)[number];

const BARRY_HARRIS = "Barry Harris's sixth and diminished";
const METHOD_NAMES: Readonly<Record<Method, string>> = {
  tritone_sub: "Tritone substitution",
  negative_harmony: "Negative harmony",
  coltrane_changes: "Coltrane changes",
  barry_harris_chords: BARRY_HARRIS,
  barry_harris_melody: BARRY_HARRIS,
  applied_dominants: "Applied dominants",
  gospel_turnaround: "Gospel turnaround (iii–vi–ii–V)",
};

const FEWEST_BEATS_TO_ALTERNATE = 2;
const BEATS_PER_ALTERNATION = 2;
const MOST_LINES_TOLD = 48;

export interface RewriteAsked extends Bars {
  method: Method;
  key: string;
}

export function rewriteAsked(input: unknown): Checked<RewriteAsked> {
  const bars = barsAsked(input);
  if ("refusal" in bars) return bars;
  const { method, key } = (input ?? {}) as Record<string, unknown>;
  if (!isOneOf(METHODS, method)) return invalidInput(`method must be one of: ${METHODS.join(", ")}.`);
  if (!isKeyAsked(key)) return invalidInput(KEY_REFUSAL);
  return { request: { ...bars.request, method, key: key.trim() } };
}

interface Planned {
  startTick: number;
  durationTicks: number;
  chord: Chord;
  passing: Chord | null;
  played: Pitch[] | null;
}

interface Change {
  from: ChordEvent[];
  to: Planned[];
}

interface LeftAlone {
  startTick: number;
  name: string;
  why: string;
}

interface Plan {
  changes: Change[];
  left: LeftAlone[];
  arrival: { startTick: number; chord: Chord } | null;
}

const leftAlone = (event: ChordEvent, why: string): LeftAlone => ({ startTick: event.startTick, name: eventName(event), why });

const NOT_A_CHORD = "SAW can't name these notes as a chord";

function eachChord(heard: readonly ChordEvent[], rewrite: (chord: Chord) => Rewrite, passing: (chord: Chord) => Chord | null = () => null): Plan {
  const plan: Plan = { changes: [], left: [], arrival: null };
  for (const event of heard) {
    const found = event.chord ? rewrite(event.chord) : { leftAlone: NOT_A_CHORD };
    if ("leftAlone" in found) plan.left.push(leftAlone(event, found.leftAlone));
    else plan.changes.push({ from: [event], to: [{ startTick: event.startTick, durationTicks: event.durationTicks, chord: found.chord, passing: passing(found.chord), played: null }] });
  }
  return plan;
}

function coltranePlan(heard: readonly ChordEvent[], meter: Meter): Checked<Plan> {
  const cycle = coltraneChanges(heard, meter);
  if ("refused" in cycle) return invalidInput(`${cycle.refused}.`);
  const from = heard.slice(0, cycle.replaced.length);
  const to = cycle.into.map((each) => ({ ...each, passing: null, played: null }));
  return { request: { changes: [{ from, to }], left: [], arrival: cycle.arrival } };
}

function leadInPlan(heard: readonly ChordEvent[], meter: Meter): Plan {
  const plan: Plan = { changes: [], left: [], arrival: null };
  for (const leadIn of appliedDominants(heard, meter)) {
    const before = heard[leadIn.target - 1];
    if ("leftAlone" in leadIn) plan.left.push(leftAlone(heard[leadIn.target], leadIn.leftAlone));
    else if (before.chord) {
      const kept = { startTick: before.startTick, durationTicks: leadIn.splitTick - before.startTick, chord: before.chord, passing: null, played: before.notes.map((note) => note.pitch).sort(byPitch) };
      const dominant = { startTick: leadIn.splitTick, durationTicks: endOf(before) - leadIn.splitTick, chord: leadIn.dominant, passing: null, played: null };
      plan.changes.push({ from: [before], to: [kept, dominant] });
    }
  }
  return plan;
}

function turnaroundPlan(heard: readonly ChordEvent[], key: Key): Checked<Plan> {
  const turnaround = gospelTurnaround(heard, key);
  if ("refused" in turnaround) return invalidInput(`${turnaround.refused}.`);
  if ("leftAlone" in turnaround) return { request: { changes: [], left: [leftAlone(turnaround.first, turnaround.leftAlone)], arrival: null } };
  const to = turnaround.into.map((each) => ({ ...each, passing: null, played: null }));
  return { request: { changes: [{ from: [...turnaround.replaced], to }], left: [], arrival: turnaround.arrival } };
}

function chordPlan(method: Exclude<Method, "barry_harris_melody">, heard: readonly ChordEvent[], key: Checked<Key>, meter: Meter): Checked<Plan> {
  switch (method) {
    case "tritone_sub":
      return { request: eachChord(heard, tritoneSub) };
    case "negative_harmony":
      return "refusal" in key ? key : { request: eachChord(heard, negativeHarmony(key.request.tonic)) };
    case "barry_harris_chords":
      return { request: eachChord(heard, sixthOf, diminishedUnder) };
    case "coltrane_changes":
      return coltranePlan(heard, meter);
    case "applied_dominants":
      return { request: leadInPlan(heard, meter) };
    case "gospel_turnaround":
      return "refusal" in key ? key : turnaroundPlan(heard, key.request);
  }
}

interface Step {
  startTick: number;
  durationTicks: number;
  pitches: Pitch[];
  velocity: number;
}

const onAStrongBeat = (tick: number, meter: Meter) => Math.floor((tick % meter.ticksPerBar) / meter.ticksPerBeat) % BEATS_PER_ALTERNATION === 0;

function beatsFrom(startTick: number, endTick: number, ticksPerBeat: number): number[] {
  const cuts = [startTick];
  for (let tick = (Math.floor(startTick / ticksPerBeat) + 1) * ticksPerBeat; tick < endTick; tick += ticksPerBeat) cuts.push(tick);
  return cuts;
}

const samePitches = (one: readonly Pitch[], other: readonly Pitch[]) => one.every((pitch, at) => pitch === other[at]);

function joinedRepeats(steps: readonly Step[]): Step[] {
  return steps.reduce<Step[]>((joined, step) => {
    const last = joined.at(-1);
    if (last && samePitches(last.pitches, step.pitches)) return [...joined.slice(0, -1), { ...last, durationTicks: last.durationTicks + step.durationTicks }];
    return [...joined, step];
  }, []);
}

function stepsOf(planned: Planned, pitches: Pitch[], velocity: number, meter: Meter): Step[] {
  const whole = { startTick: planned.startTick, durationTicks: planned.durationTicks, pitches, velocity };
  if (!planned.passing || planned.durationTicks < FEWEST_BEATS_TO_ALTERNATE * meter.ticksPerBeat) return [whole];
  const passing = pitches.map(stepDownInto(toneClassesOf(planned.passing)));
  const endTick = planned.startTick + planned.durationTicks;
  const cuts = beatsFrom(planned.startTick, endTick, meter.ticksPerBeat);
  return joinedRepeats(
    cuts.map((tick, at) => ({
      startTick: tick,
      durationTicks: (cuts[at + 1] ?? endTick) - tick,
      pitches: at === 0 || onAStrongBeat(tick, meter) ? pitches : passing,
      velocity,
    })),
  );
}

interface Voiced {
  steps: Step[];
  last: Pitch[] | null;
}

const VOICES_LED = 4;

function voicingsOf(to: readonly Planned[], before: Pitch[] | null): Pitch[][] | null {
  const voiced: Pitch[][] = [];
  let leading = before;
  for (const { chord, played } of to) {
    const pitches = played ?? voicingAfter(leading, { tones: fourTones(chord), bass: chord.bass }, ANY_VOICING)?.pitches;
    if (!pitches) return null;
    voiced.push(pitches);
    if (pitches.length === VOICES_LED) leading = pitches;
  }
  return voiced;
}

function voicedChange(change: Change, before: Pitch[] | null, meter: Meter): Voiced | null {
  const voiced = voicingsOf(change.to, before);
  if (!voiced) return null;
  const steps = change.to.flatMap((planned, at) => stepsOf(planned, voiced[at], change.from[0].velocity, meter));
  return { steps, last: voiced.at(-1) ?? before };
}

interface ChangeLookup {
  changeOf: Map<ChordEvent, Change>;
  replaced: Set<ChordEvent>;
}

function voicedThrough(voiced: Voiced, event: ChordEvent, { changeOf, replaced }: ChangeLookup, meter: Meter): Voiced | null {
  const change = changeOf.get(event);
  if (!change) return replaced.has(event) ? voiced : { ...voiced, last: event.played };
  const next = voicedChange(change, voiced.last, meter);
  return next && { steps: [...voiced.steps, ...next.steps], last: next.last };
}

function voicedSteps(heard: readonly ChordEvent[], changes: readonly Change[], meter: Meter): Step[] | null {
  const lookup: ChangeLookup = { changeOf: new Map(changes.map((change) => [change.from[0], change])), replaced: new Set(changes.flatMap((change) => change.from)) };
  let voiced: Voiced = { steps: [], last: null };
  for (const event of heard) {
    const next = voicedThrough(voiced, event, lookup, meter);
    if (!next) return null;
    voiced = next;
  }
  return voiced.steps;
}

const names = (chords: readonly Chord[]) => chords.map(chordName).join(" ");

function changeWords(change: Change, meter: Meter, arrival: Plan["arrival"]): string {
  const at = positionText(change.from[0].startTick, meter);
  const { chord, passing } = change.to[0];
  if (passing) return `${eventName(change.from[0])} → ${chordName(chord)} and ${chordName(passing)} at ${at}`;
  const before = change.from.map(eventName).join(" ");
  const arriving = arrival ? `, arriving at ${chordName(arrival.chord)} at ${positionText(arrival.startTick, meter)}` : "";
  return `${before} → ${names(change.to.map((each) => each.chord))} at ${at}${arriving}`;
}

const leftLine = (left: LeftAlone, meter: Meter) => `${positionText(left.startTick, meter)} ${left.name}: left alone (${left.why})`;

const stepLines = (step: Step, meter: Meter) => step.pitches.map((pitch) => noteLine(step.startTick, pitch, step.durationTicks, step.velocity, meter));

export interface Rewritten {
  write: NotesWrite | null;
  told: string;
}

type Outcome = { written: Written } | { unchanged: string[] };

interface Written {
  replaced: Set<NoteView>;
  lines: string[];
  summary: string;
  left: string[];
}

function toldOf(where: string, written: Written | null, left: readonly string[]): string {
  const head = written ? `Proposed on ${where}: ${written.summary}` : `Nothing to rewrite on ${where}.`;
  return [head, ...capped(left, MOST_LINES_TOLD, "left alone")].join("\n");
}

function writeOf(project: ProjectView, span: TrackBars, written: Written, onTrack: readonly NoteView[]): NotesWrite {
  const kept = keptLines(onTrack, span, written.replaced, meterOf(project));
  return { track: span.track.name, startBar: span.startBar, endBar: span.endBar, notes: [...kept, ...written.lines].join("\n"), variation: null, summary: written.summary };
}

function chordsWritten(method: Exclude<Method, "barry_harris_melody">, project: ProjectView, heard: readonly ChordEvent[], key: Checked<Key>): Checked<Outcome> {
  const meter = meterOf(project);
  const plan = chordPlan(method, heard, key, meter);
  if ("refusal" in plan) return plan;
  const { changes, left, arrival } = plan.request;
  const leftLines = left.map((each) => leftLine(each, meter));
  if (changes.length === 0) return { request: { unchanged: leftLines } };
  const steps = voicedSteps(heard, changes, meter);
  if (!steps) return invalidInput(noVoicingFits("the new chords"));
  return {
    request: {
      written: {
        replaced: new Set(changes.flatMap((change) => change.from.flatMap((event) => event.notes))),
        lines: steps.flatMap((step) => stepLines(step, meter)),
        summary: `${METHOD_NAMES[method]}: ${changes.map((change) => changeWords(change, meter, arrival)).join("; ")}`,
        left: leftLines,
      },
    },
  };
}

const overlaps = (one: NoteView, other: NoteView) => one.startTick < endOf(other) && other.startTick < endOf(one);

const melodyOf = (notes: readonly NoteView[]): NoteView[] =>
  notes.filter((note) => !notes.some((other) => other.pitch > note.pitch && overlaps(note, other)));

interface MelodyHarmonised {
  lines: string[];
  left: string[];
  harmonised: NoteView[];
}

function harmonisedMelody(melody: readonly NoteView[], key: Key, meter: Meter): MelodyHarmonised {
  const lines: string[] = [];
  const left: string[] = [];
  const harmonised: NoteView[] = [];
  for (const note of melody) {
    const found = barryHarrisUnder(note.pitch, key);
    if ("leftAlone" in found) {
      left.push(`${positionText(note.startTick, meter)} ${pitchName(note.pitch)}: left alone (${found.leftAlone})`);
    } else {
      harmonised.push(note);
      lines.push(...found.pitches.slice(0, -1).map((pitch) => noteLine(note.startTick, pitch, note.durationTicks, note.velocity, meter)));
    }
  }
  return { lines, left, harmonised };
}

function melodyWritten(project: ProjectView, onTrack: readonly NoteView[], span: TrackBars, key: Key): Checked<Outcome> {
  const meter = meterOf(project);
  const inSpan = onTrack.filter((note) => note.startTick >= span.fromTick && note.startTick < span.toTick);
  const melody = melodyOf(inSpan).sort((one, other) => one.startTick - other.startTick);
  const { lines, left, harmonised } = harmonisedMelody(melody, key, meter);
  if (harmonised.length === 0) return { request: { unchanged: left } };
  const underneath = (note: NoteView) => !melody.includes(note) && note.lyric === "" && harmonised.some((each) => overlaps(each, note));
  const replaced = new Set(inSpan.filter(underneath));
  const removed = replaced.size > 0 ? [`${plural(replaced.size, "note")} sounding under the harmonised melody taken out`] : [];
  const sixth = sixthOfKey(key);
  const summary = `${BARRY_HARRIS}: ${plural(harmonised.length, "melody note")} harmonised with ${chordName(sixth)} and ${chordName(diminishedUnder(sixth))}`;
  return { request: { written: { replaced, lines, summary, left: [...removed, ...left] } } };
}

function outcomeOf(project: ProjectView, asked: RewriteAsked, span: TrackBars, onTrack: readonly NoteView[]): Checked<Outcome> {
  const key = keyOf(project, asked.key);
  if (asked.method === "barry_harris_melody") return "refusal" in key ? key : melodyWritten(project, onTrack, span, key.request);
  return chordsWritten(asked.method, project, chordsHeard(onTrack, span), key);
}

export function rewrittenWrite(project: ProjectView, asked: RewriteAsked): Checked<Rewritten> {
  const span = barSpanIn(project, asked);
  if ("refusal" in span) return span;
  const { track, startBar, endBar } = span.request;
  const where = `${track.name}, bars ${startBar} to ${endBar}`;
  const onTrack = project.notes.filter((note) => note.trackId === track.id);
  if (asked.method !== "barry_harris_melody" && chordsHeard(onTrack, span.request).length === 0) {
    return { request: { write: null, told: noChordsOn(where) } };
  }
  const outcome = outcomeOf(project, asked, span.request, onTrack);
  if ("refusal" in outcome) return outcome;
  if ("unchanged" in outcome.request) return { request: { write: null, told: toldOf(where, null, outcome.request.unchanged) } };
  const { written } = outcome.request;
  return { request: { write: writeOf(project, span.request, written, onTrack), told: toldOf(where, written, written.left) } };
}
