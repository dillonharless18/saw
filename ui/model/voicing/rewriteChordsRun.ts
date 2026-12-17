import type { NotesWrite, NoteView, ProjectView } from "../../bridge";
import { pitchName, positionText, type Meter } from "../../pianoRoll/noteText";
import { barRangeAsked, barSpanIn, type BarRefusals, type Bars, type TrackBars } from "../barRange";
import { invalidInput, type Checked } from "../toolRequests";
import { chordName, fourTones, toneClassesOf, type Chord } from "./chords";
import { letterClassOf, pitchClassOf, type Pitch, type PitchClass } from "./pitches";
import { barryHarrisUnder, coltraneChanges, diminishedUnder, negativeHarmony, sixthOf, sixthOfKey, tritoneSub, type Key, type Rewrite } from "./rewrites";
import { byPitch, capped, chordsHeard, eventName, keptLines, meterOf, noteLine, type ChordEvent } from "./voiceChordsRun";
import { firstVoicing, nextVoicing, type Choices } from "./voiceLead";
import { DEFAULT_RANGES } from "./voicings";

export const METHODS = ["tritone_sub", "negative_harmony", "coltrane_changes", "barry_harris_chords", "barry_harris_melody"] as const;
export type Method = (typeof METHODS)[number];

const BARRY_HARRIS = "Barry Harris's sixth and diminished";
export const METHOD_NAMES: Readonly<Record<Method, string>> = {
  tritone_sub: "Tritone substitution",
  negative_harmony: "Negative harmony",
  coltrane_changes: "Coltrane changes",
  barry_harris_chords: BARRY_HARRIS,
  barry_harris_melody: BARRY_HARRIS,
};

export const PROJECT_KEY = "";
const MINOR_THIRD = 3;
const MAJOR_THIRD = 4;
const MOST_LINES_TOLD = 48;
const KEY_NAME = /^([A-G])(#|b|)(m?)$/;

export interface RewriteAsked extends Bars {
  method: Method;
  key: string;
}

const REWRITE_BAR_REFUSALS: BarRefusals = {
  unnamedTrack: "track must name a track exactly as listed.",
  onlyOneBar: "give both start_bar and end_bar, or 0 for both for the whole track.",
};

const isMethod = (value: unknown): value is Method => METHODS.some((method) => method === value);

export function rewriteAsked(input: unknown): Checked<RewriteAsked> {
  const bars = barRangeAsked(input, REWRITE_BAR_REFUSALS);
  if ("refusal" in bars) return bars;
  const { method, key } = (input ?? {}) as Record<string, unknown>;
  if (!isMethod(method)) return invalidInput(`method must be one of: ${METHODS.join(", ")}.`);
  if (typeof key !== "string" || (key !== PROJECT_KEY && !KEY_NAME.test(key.trim()))) {
    return invalidInput('key must be a key such as C, Bb or F#m (m for minor), or "" for the project\'s key.');
  }
  return { request: { ...bars.request, method, key: key.trim() } };
}

function keyOf(project: ProjectView, asked: string): Checked<Key> {
  if (asked === PROJECT_KEY) {
    if (!project.key) return invalidInput("the project has no key set; name one, such as C or Am.");
    const { root, pitchClasses } = project.key;
    const has = (interval: number) => pitchClasses.includes(pitchClassOf(root + interval));
    return { request: { tonic: root, minor: has(MINOR_THIRD) && !has(MAJOR_THIRD) } };
  }
  const [, letter, accidental, minor] = KEY_NAME.exec(asked)!;
  return { request: { tonic: letterClassOf(letter, accidental), minor: minor === "m" } };
}

interface Planned {
  startTick: number;
  durationTicks: number;
  chord: Chord;
  passing: Chord | null;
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
  arrival: ChordEvent | null;
}

const leftAlone = (event: ChordEvent, why: string): LeftAlone => ({ startTick: event.startTick, name: eventName(event), why });

const NOT_A_CHORD = "SAW can't name these notes as a chord";

function eachChord(heard: readonly ChordEvent[], rewrite: (chord: Chord) => Rewrite, passing: (chord: Chord) => Chord | null = () => null): Plan {
  const plan: Plan = { changes: [], left: [], arrival: null };
  for (const event of heard) {
    const found = event.chord ? rewrite(event.chord) : { leftAlone: NOT_A_CHORD };
    if ("leftAlone" in found) plan.left.push(leftAlone(event, found.leftAlone));
    else plan.changes.push({ from: [event], to: [{ startTick: event.startTick, durationTicks: event.durationTicks, chord: found.chord, passing: passing(found.chord) }] });
  }
  return plan;
}

function coltranePlan(heard: readonly ChordEvent[], ticksPerBeat: number): Checked<Plan> {
  const cycle = coltraneChanges(heard, ticksPerBeat);
  if ("refused" in cycle) return invalidInput(`${cycle.refused}.`);
  const from = heard.slice(0, cycle.replaced.length);
  const to = cycle.into.map((each) => ({ ...each, chord: each.chord!, passing: null }));
  return { request: { changes: [{ from, to }], left: [], arrival: heard[cycle.replaced.length] } };
}

function chordPlan(method: Exclude<Method, "barry_harris_melody">, heard: readonly ChordEvent[], key: Checked<Key>, ticksPerBeat: number): Checked<Plan> {
  switch (method) {
    case "tritone_sub":
      return { request: eachChord(heard, tritoneSub) };
    case "negative_harmony":
      return "refusal" in key ? key : { request: eachChord(heard, negativeHarmony(key.request.tonic)) };
    case "barry_harris_chords":
      return { request: eachChord(heard, sixthOf, diminishedUnder) };
    case "coltrane_changes":
      return coltranePlan(heard, ticksPerBeat);
  }
}

const stepDownInto = (tones: readonly PitchClass[]) => (pitch: Pitch) => {
  let below = pitch - 1;
  while (!tones.includes(pitchClassOf(below))) below -= 1;
  return below;
};

interface Step {
  startTick: number;
  durationTicks: number;
  pitches: Pitch[];
}

function stepsOf(planned: Planned, pitches: Pitch[], ticksPerBeat: number): Step[] {
  const beats = Math.floor(planned.durationTicks / ticksPerBeat);
  if (!planned.passing || beats < 2) return [{ startTick: planned.startTick, durationTicks: planned.durationTicks, pitches }];
  const passing = pitches.map(stepDownInto(toneClassesOf(planned.passing)));
  return Array.from({ length: beats }, (_, beat) => ({
    startTick: planned.startTick + beat * ticksPerBeat,
    durationTicks: beat === beats - 1 ? planned.durationTicks - beat * ticksPerBeat : ticksPerBeat,
    pitches: beat % 2 === 0 ? pitches : passing,
  }));
}

const CHOICES: Choices = { instrument: "any", range: DEFAULT_RANGES.any, fits: () => true };

function voicedSteps(heard: readonly ChordEvent[], changes: readonly Change[], ticksPerBeat: number): Step[] | null {
  const changeOf = new Map(changes.map((change) => [change.from[0], change]));
  let previous: Pitch[] | null = null;
  const steps: Step[] = [];
  for (const event of heard) {
    const change = changeOf.get(event);
    if (!change) {
      if (!changes.some((each) => each.from.includes(event))) previous = event.played;
      continue;
    }
    for (const planned of change.to) {
      const toVoice = { tones: fourTones(planned.chord), bass: planned.chord.bass };
      const voicing = previous ? nextVoicing(previous, toVoice, CHOICES) : firstVoicing(toVoice, CHOICES, null);
      if (!voicing) return null;
      previous = voicing.pitches;
      steps.push(...stepsOf(planned, voicing.pitches, ticksPerBeat));
    }
  }
  return steps;
}

const names = (chords: readonly Chord[]) => chords.map(chordName).join(" ");

function changeWords(change: Change, method: Method, meter: Meter, arrival: ChordEvent | null): string {
  const at = positionText(change.from[0].startTick, meter);
  if (method === "barry_harris_chords") return `${eventName(change.from[0])} → ${chordName(change.to[0].chord)} and ${chordName(change.to[0].passing!)} at ${at}`;
  const before = change.from.map(eventName).join(" ");
  const arriving = arrival ? `, arriving at ${eventName(arrival)} at ${positionText(arrival.startTick, meter)}` : "";
  return `${before} → ${names(change.to.map((each) => each.chord))} at ${at}${arriving}`;
}

const leftLine = (left: LeftAlone, meter: Meter) => `${positionText(left.startTick, meter)} ${left.name}: left alone (${left.why})`;

const stepLines = (step: Step, velocity: number, meter: Meter) => step.pitches.map((pitch) => noteLine(step.startTick, pitch, step.durationTicks, velocity, meter));

export interface Rewritten {
  write: NotesWrite | null;
  told: string;
}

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

function chordsWritten(method: Exclude<Method, "barry_harris_melody">, project: ProjectView, heard: readonly ChordEvent[], key: Checked<Key>): Checked<Written | string[]> {
  const meter = meterOf(project);
  const plan = chordPlan(method, heard, key, project.ticksPerBeat);
  if ("refusal" in plan) return plan;
  const { changes, left, arrival } = plan.request;
  const leftLines = left.map((each) => leftLine(each, meter));
  if (changes.length === 0) return { request: leftLines };
  const steps = voicedSteps(heard, changes, project.ticksPerBeat);
  if (!steps) return invalidInput("no voicing of the new chords fits from C3 to C6.");
  const velocity = changes[0].from[0].velocity;
  return {
    request: {
      replaced: new Set(changes.flatMap((change) => change.from.flatMap((event) => event.notes))),
      lines: steps.flatMap((step) => stepLines(step, velocity, meter)),
      summary: `${METHOD_NAMES[method]}: ${changes.map((change) => changeWords(change, method, meter, arrival)).join("; ")}`,
      left: leftLines,
    },
  };
}

function melodyWritten(project: ProjectView, onTrack: readonly NoteView[], span: TrackBars, key: Key): Checked<Written | string[]> {
  const meter = meterOf(project);
  const struck = new Map<number, NoteView[]>();
  for (const note of onTrack) if (note.startTick >= span.fromTick && note.startTick < span.toTick) struck.set(note.startTick, [...(struck.get(note.startTick) ?? []), note]);
  const replaced = new Set<NoteView>();
  const lines: string[] = [];
  const left: string[] = [];
  for (const together of [...struck.values()]) {
    const sorted = [...together].sort((one, other) => byPitch(one.pitch, other.pitch));
    const melody = sorted[sorted.length - 1];
    const found = barryHarrisUnder(melody.pitch, key);
    const at = positionText(melody.startTick, meter);
    if ("leftAlone" in found) {
      left.push(`${at} ${pitchName(melody.pitch)}: left alone (${found.leftAlone})`);
      continue;
    }
    for (const note of sorted.slice(0, -1)) replaced.add(note);
    lines.push(...found.pitches.slice(0, -1).map((pitch) => noteLine(melody.startTick, pitch, melody.durationTicks, melody.velocity, meter)));
  }
  const count = struck.size - left.length;
  if (count === 0) return { request: left };
  const sixth = sixthOfKey(key);
  const summary = `${BARRY_HARRIS}: ${count} melody note${count === 1 ? "" : "s"} harmonised with ${chordName(sixth)} and ${chordName(diminishedUnder(sixth))}`;
  return { request: { replaced, lines, summary, left } };
}

export function rewrittenWrite(project: ProjectView, asked: RewriteAsked): Checked<Rewritten> {
  const span = barSpanIn(project, asked);
  if ("refusal" in span) return span;
  const { track, startBar, endBar } = span.request;
  const where = `${track.name}, bars ${startBar} to ${endBar}`;
  const onTrack = project.notes.filter((note) => note.trackId === track.id);
  const key = keyOf(project, asked.key);
  let written: Checked<Written | string[]>;
  if (asked.method === "barry_harris_melody") {
    if ("refusal" in key) return key;
    written = melodyWritten(project, onTrack, span.request, key.request);
  } else {
    const heard = chordsHeard(onTrack, span.request);
    if (heard.length === 0) return { request: { write: null, told: `No chords (three or more different notes struck together) on ${where}.` } };
    written = chordsWritten(asked.method, project, heard, key);
  }
  if ("refusal" in written) return written;
  if (Array.isArray(written.request)) return { request: { write: null, told: toldOf(where, null, written.request) } };
  return { request: { write: writeOf(project, span.request, written.request, onTrack), told: toldOf(where, written.request, written.request.left) } };
}
