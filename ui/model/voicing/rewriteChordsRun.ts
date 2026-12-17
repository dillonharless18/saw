import type { NotesWrite, NoteView, ProjectView } from "../../bridge";
import { pitchName, positionText, type Meter } from "../../pianoRoll/noteText";
import { barSpanIn, type Bars, type TrackBars } from "../barRange";
import { invalidInput, type Checked } from "../toolRequests";
import { chordName, fourTones, toneClassesOf, type Chord } from "./chords";
import { letterClassOf, pitchClassOf, type Pitch } from "./pitches";
import { barryHarrisUnder, coltraneChanges, diminishedUnder, MAJOR_THIRD, MINOR_THIRD, negativeHarmony, sixthOf, sixthOfKey, stepDownInto, tritoneSub, type Key, type Rewrite } from "./rewrites";
import { barsAsked, capped, chordsHeard, eventName, keptLines, meterOf, noteLine, type ChordEvent } from "./voiceChordsRun";
import { firstVoicing, nextVoicing, type Choices } from "./voiceLead";
import { DEFAULT_RANGES } from "./voicings";

export const METHODS = ["tritone_sub", "negative_harmony", "coltrane_changes", "barry_harris_chords", "barry_harris_melody"] as const;
export type Method = (typeof METHODS)[number];

const BARRY_HARRIS = "Barry Harris's sixth and diminished";
const METHOD_NAMES: Readonly<Record<Method, string>> = {
  tritone_sub: "Tritone substitution",
  negative_harmony: "Negative harmony",
  coltrane_changes: "Coltrane changes",
  barry_harris_chords: BARRY_HARRIS,
  barry_harris_melody: BARRY_HARRIS,
};

const PROJECT_KEY = "";
const FEWEST_BEATS_TO_ALTERNATE = 2;
const BEATS_PER_ALTERNATION = 2;
const MOST_LINES_TOLD = 48;
const KEY_NAME = /^([A-G])(#|b|)(m?)$/;

export interface RewriteAsked extends Bars {
  method: Method;
  key: string;
}

const isMethod = (value: unknown): value is Method => METHODS.some((method) => method === value);

export function rewriteAsked(input: unknown): Checked<RewriteAsked> {
  const bars = barsAsked(input);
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
  arrival: { startTick: number; chord: Chord } | null;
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

function coltranePlan(heard: readonly ChordEvent[], meter: Meter): Checked<Plan> {
  const cycle = coltraneChanges(heard, meter);
  if ("refused" in cycle) return invalidInput(`${cycle.refused}.`);
  const from = heard.slice(0, cycle.replaced.length);
  const to = cycle.into.map((each) => ({ ...each, passing: null }));
  return { request: { changes: [{ from, to }], left: [], arrival: cycle.arrival } };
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

const CHOICES: Choices = { instrument: "any", range: DEFAULT_RANGES.any, fits: () => true };

function voicedSteps(heard: readonly ChordEvent[], changes: readonly Change[], meter: Meter): Step[] | null {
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
      steps.push(...stepsOf(planned, voicing.pitches, change.from[0].velocity, meter));
    }
  }
  return steps;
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
  if (!steps) return invalidInput(`no voicing of the new chords fits from ${pitchName(CHOICES.range.lowest)} to ${pitchName(CHOICES.range.highest)}.`);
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

const endOf = (note: NoteView) => note.startTick + note.durationTicks;
const overlaps = (one: NoteView, other: NoteView) => one.startTick < endOf(other) && other.startTick < endOf(one);

const melodyOf = (notes: readonly NoteView[]): NoteView[] =>
  notes.filter((note) => !notes.some((other) => other.pitch > note.pitch && overlaps(note, other)));

function melodyWritten(project: ProjectView, onTrack: readonly NoteView[], span: TrackBars, key: Key): Checked<Outcome> {
  const meter = meterOf(project);
  const inSpan = onTrack.filter((note) => note.startTick >= span.fromTick && note.startTick < span.toTick);
  const melody = melodyOf(inSpan).sort((one, other) => one.startTick - other.startTick);
  const lines: string[] = [];
  const left: string[] = [];
  const harmonised: NoteView[] = [];
  for (const note of melody) {
    const found = barryHarrisUnder(note.pitch, key);
    if ("leftAlone" in found) {
      left.push(`${positionText(note.startTick, meter)} ${pitchName(note.pitch)}: left alone (${found.leftAlone})`);
      continue;
    }
    harmonised.push(note);
    lines.push(...found.pitches.slice(0, -1).map((pitch) => noteLine(note.startTick, pitch, note.durationTicks, note.velocity, meter)));
  }
  if (harmonised.length === 0) return { request: { unchanged: left } };
  const underneath = (note: NoteView) => !melody.includes(note) && note.lyric === "" && harmonised.some((each) => overlaps(each, note));
  const replaced = new Set(inSpan.filter(underneath));
  const removed = replaced.size > 0 ? [`${replaced.size} note${replaced.size === 1 ? "" : "s"} sounding under the harmonised melody taken out`] : [];
  const count = harmonised.length;
  const sixth = sixthOfKey(key);
  const summary = `${BARRY_HARRIS}: ${count} melody note${count === 1 ? "" : "s"} harmonised with ${chordName(sixth)} and ${chordName(diminishedUnder(sixth))}`;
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
    return { request: { write: null, told: `No chords (three or more different notes struck together) on ${where}.` } };
  }
  const outcome = outcomeOf(project, asked, span.request, onTrack);
  if ("refusal" in outcome) return outcome;
  if ("unchanged" in outcome.request) return { request: { write: null, told: toldOf(where, null, outcome.request.unchanged) } };
  const { written } = outcome.request;
  return { request: { write: writeOf(project, span.request, written, onTrack), told: toldOf(where, written, written.left) } };
}
