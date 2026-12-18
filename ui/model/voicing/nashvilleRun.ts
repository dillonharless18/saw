import type { NotesWrite, NoteView, ProjectView } from "../../bridge";
import { positionText, TICKS_PER_QUARTER, type Meter } from "../../pianoRoll/noteText";
import { barSpanIn, type Bars, type TrackBars } from "../barRange";
import { invalidInput, type Checked } from "../toolRequests";
import { chordName, fourTones, rootName, type Chord } from "./chords";
import { isKeyAsked, KEY_REFUSAL, keyOf } from "./keys";
import { chartNamed, fromNumbers, toNumbers, type Chart, type ChartBar, type Charted, type Sounding } from "./nashville";
import type { Pitch } from "./pitches";
import { barsAsked, capped, chordsHeard, eventName, keptLines, meterOf, noChordsOn, noteLine, noVoicingFits, type ChordEvent } from "./voiceChordsRun";
import { ANY_VOICING, voicingsInTurn } from "./voiceLead";

const WRITTEN_VELOCITY = 80;
const MOST_UNNAMED_TOLD = 24;
const MOST_BARS_ON_THE_CARD = 16;

export interface ChartAsked extends Bars {
  key: string;
}

export interface FromNumbersAsked {
  track: string;
  startBar: number;
  chart: string;
  key: string;
}

export function chartAsked(input: unknown): Checked<ChartAsked> {
  const bars = barsAsked(input);
  if ("refusal" in bars) return bars;
  const { key } = (input ?? {}) as Record<string, unknown>;
  if (!isKeyAsked(key)) return invalidInput(KEY_REFUSAL);
  return { request: { ...bars.request, key: key.trim() } };
}

export function fromNumbersAsked(input: unknown): Checked<FromNumbersAsked> {
  const { track, start_bar: startBar, chart, key } = (input ?? {}) as Record<string, unknown>;
  if (typeof track !== "string" || track.trim() === "") return invalidInput("track must name a track exactly as listed.");
  if (typeof startBar !== "number" || !Number.isInteger(startBar) || startBar < 1) return invalidInput("start_bar must be the bar the chart starts on, counted from 1.");
  if (typeof chart !== "string") return invalidInput('chart must be a chart in numbers, such as "1 6m 4 5".');
  if (!isKeyAsked(key)) return invalidInput(KEY_REFUSAL);
  return { request: { track, startBar, chart, key: key.trim() } };
}

const beatsPerBarOf = (meter: Meter) => Math.round(meter.ticksPerBar / meter.ticksPerBeat);
const EIGHTH = TICKS_PER_QUARTER / 2;
const ON_THE_BEAT = TICKS_PER_QUARTER / 8;
const pushOf = (meter: Meter) => Math.min(EIGHTH, meter.ticksPerBeat);
const barLineAfter = (tick: number, meter: Meter) => Math.ceil(tick / meter.ticksPerBar) * meter.ticksPerBar;
const beatAfter = (tick: number, meter: Meter) => Math.ceil(tick / meter.ticksPerBeat) * meter.ticksPerBeat;
const endOf = ({ startTick, durationTicks }: { startTick: number; durationTicks: number }) => startTick + durationTicks;

interface Ruling {
  event: ChordEvent;
  from: number;
  until: number;
  push: boolean;
}

function startOf(event: ChordEvent, meter: Meter): { from: number; push: boolean } {
  const start = event.startTick;
  const heldOver = (tick: number) => endOf(event) > tick;
  const pushedOnto = (tick: number) => tick - start > ON_THE_BEAT && tick - start <= pushOf(meter) && heldOver(tick);
  const barLine = barLineAfter(start, meter);
  if (pushedOnto(barLine)) return { from: barLine, push: true };
  const nearest = Math.round(start / meter.ticksPerBeat) * meter.ticksPerBeat;
  if (Math.abs(start - nearest) <= ON_THE_BEAT) return { from: nearest, push: false };
  const beat = beatAfter(start, meter);
  if (pushedOnto(beat)) return { from: beat, push: true };
  return { from: beat - meter.ticksPerBeat, push: false };
}

function rulings(heard: readonly ChordEvent[], meter: Meter): Ruling[] {
  const started = heard.map((event) => ({ event, ...startOf(event, meter) }));
  return started.map((each, at) => {
    const next = started.slice(at + 1).find((other) => other.from > each.from);
    const ringsTo = barLineAfter(endOf(each.event), meter);
    return { ...each, until: Math.min(next?.from ?? Infinity, ringsTo) };
  });
}

const FROM_THE_START = 0;

function rulingsIn(onTrack: readonly NoteView[], span: Pick<TrackBars, "fromTick" | "toTick">, meter: Meter): Ruling[] {
  return rulings(chordsHeard(onTrack, { fromTick: FROM_THE_START, toTick: span.toTick }), meter).filter(
    (each) => each.until > each.from && each.until > span.fromTick && each.from < span.toTick,
  );
}

const soundingOfEvent = (event: ChordEvent): Sounding => (event.chord ? { chord: event.chord } : { unnamed: eventName(event) });
const sameSounding = (one: Sounding, other: Sounding) =>
  "chord" in one && "chord" in other ? chordName(one.chord) === chordName(other.chord) : "noChord" in one ? "noChord" in other : "unnamed" in one && "unnamed" in other && one.unnamed === other.unnamed;

function slotAt(tick: number, latestFirst: readonly Ruling[]): Charted {
  const ruling = latestFirst.find((each) => each.from <= tick && tick < each.until);
  if (!ruling) return { sounding: { noChord: true }, beats: 1, push: false, diamond: false };
  return { sounding: soundingOfEvent(ruling.event), beats: 1, push: ruling.push && ruling.from === tick, diamond: false };
}

const heldOn = (last: Charted | undefined, slot: Charted): last is Charted => last !== undefined && !slot.push && sameSounding(last.sounding, slot.sounding);

function joinedHeld(slots: readonly Charted[]): Charted[] {
  return slots.reduce<Charted[]>((joined, slot) => {
    const last = joined.at(-1);
    return heldOn(last, slot) ? [...joined.slice(0, -1), { ...last, beats: last.beats + slot.beats }] : [...joined, slot];
  }, []);
}

function barOf(barStart: number, ruled: readonly Ruling[], meter: Meter): ChartBar {
  const latestFirst = [...ruled].reverse();
  return joinedHeld(Array.from({ length: beatsPerBarOf(meter) }, (_, beat) => slotAt(barStart + beat * meter.ticksPerBeat, latestFirst)));
}

function chartOfTrack(onTrack: readonly NoteView[], span: Pick<TrackBars, "fromTick" | "toTick">, meter: Meter): { chart: Chart; heard: ChordEvent[] } {
  const ruled = rulingsIn(onTrack, span, meter).map((each) => (each.from < span.fromTick ? { ...each, from: span.fromTick, push: false } : each));
  const chart: ChartBar[] = [];
  for (let barStart = span.fromTick; barStart < span.toTick; barStart += meter.ticksPerBar) chart.push(barOf(barStart, ruled, meter));
  return { chart, heard: ruled.map((each) => each.event) };
}

export function numbersTold(project: ProjectView, asked: ChartAsked): Checked<string> {
  const span = barSpanIn(project, asked);
  if ("refusal" in span) return span;
  const key = keyOf(project, asked.key);
  if ("refusal" in key) return key;
  const { track, startBar, endBar } = span.request;
  const where = `${track.name}, bars ${startBar} to ${endBar}`;
  const meter = meterOf(project);
  const { chart, heard } = chartOfTrack(project.notes.filter((note) => note.trackId === track.id), span.request, meter);
  if (heard.length === 0) return { request: noChordsOn(where) };
  const unnamed = heard.filter((event) => !event.chord).map((event) => `${positionText(event.startTick, meter)} ${eventName(event)}`);
  const unnamedLines = unnamed.length > 0 ? ["Shown as ?, notes SAW can't name as a chord:", ...capped(unnamed, MOST_UNNAMED_TOLD, "chords")] : [];
  return {
    request: [
      `${where} in numbers, counted from ${rootName(key.request.tonic)}, ${beatsPerBarOf(meter)} beats to a bar:`,
      toNumbers(chart, key.request.tonic),
      "In letters:",
      chartNamed(chart),
      ...unnamedLines,
    ].join("\n"),
  };
}

interface Strike {
  startTick: number;
  durationTicks: number;
  chord: Chord;
}

const pushedEarlyBy = (slot: Charted, tick: number, earliest: number, meter: Meter) => (slot.push && tick - pushOf(meter) >= earliest ? pushOf(meter) : 0);

function strikesOf(chart: Chart, fromTick: number, earliest: number, meter: Meter): Strike[] {
  const strikes: Strike[] = [];
  let tick = fromTick;
  for (const slot of chart.flat()) {
    const durationTicks = slot.beats * meter.ticksPerBeat;
    const early = pushedEarlyBy(slot, tick, earliest, meter);
    const before = strikes.at(-1);
    if (before && endOf(before) === tick) before.durationTicks -= early;
    if ("chord" in slot.sounding) strikes.push({ startTick: tick - early, durationTicks: durationTicks + early, chord: slot.sounding.chord });
    tick += durationTicks;
  }
  return strikes;
}

function voicedLines(strikes: readonly Strike[], before: Pitch[] | null, meter: Meter): string[] | null {
  const voiced = voicingsInTurn(strikes.map(({ chord }) => ({ tones: fourTones(chord), bass: chord.bass ?? chord.root })), before, ANY_VOICING);
  return voiced && strikes.flatMap((strike, at) => voiced[at].map((pitch) => noteLine(strike.startTick, pitch, strike.durationTicks, WRITTEN_VELOCITY, meter)));
}

const chordBefore = (onTrack: readonly NoteView[], fromTick: number, meter: Meter): Pitch[] | null =>
  chordsHeard(onTrack, { fromTick: Math.max(FROM_THE_START, fromTick - meter.ticksPerBar), toTick: fromTick }).at(-1)?.played ?? null;

function cardLine(chart: Chart): string {
  const shown = chartNamed(chart.slice(0, MOST_BARS_ON_THE_CARD)).replace(/\n/g, " ");
  return chart.length > MOST_BARS_ON_THE_CARD ? `${shown} …` : shown;
}

interface Edges {
  writeFrom: number;
  cutAt: number;
  removed: ChordEvent[];
  cut: ChordEvent[];
  pushedOut: ChordEvent[];
  pushIntoTheStart: boolean;
}

function edgesOf(onTrack: readonly NoteView[], span: TrackBars, chart: Chart, meter: Meter): Edges {
  const pushIntoTheStart = chart[0][0].push;
  const canPushEarly = pushIntoTheStart && span.fromTick > FROM_THE_START;
  const cutAt = canPushEarly ? span.fromTick - pushOf(meter) : span.fromTick;
  const before = chordsHeard(onTrack, { fromTick: FROM_THE_START, toTick: span.fromTick });
  const pushedIn = before.filter((event) => startOf(event, meter).from >= span.fromTick);
  const cut = before.filter((event) => !pushedIn.includes(event) && endOf(event) > cutAt);
  const inSpan = chordsHeard(onTrack, span);
  const pushedOut = inSpan.filter((event) => startOf(event, meter).from >= span.toTick);
  const removed = [...pushedIn, ...inSpan.filter((event) => !pushedOut.includes(event))];
  const earliest = Math.min(cutAt, ...[...pushedIn, ...cut].map((event) => event.startTick));
  const writeFrom = Math.floor(earliest / meter.ticksPerBar) * meter.ticksPerBar;
  return { writeFrom, cutAt, removed, cut, pushedOut, pushIntoTheStart: pushIntoTheStart && !canPushEarly };
}

const cutLines = (events: readonly ChordEvent[], cutAt: number, meter: Meter) =>
  events.flatMap((event) =>
    event.notes.filter((note) => note.startTick < cutAt).map((note) => noteLine(note.startTick, note.pitch, Math.min(note.durationTicks, cutAt - note.startTick), note.velocity, meter, note.lyric)),
  );

function endedBeforePushes(strikes: Strike[], pushedOut: readonly ChordEvent[], toTick: number): Strike[] {
  const firstPushed = Math.min(toTick, ...pushedOut.map((event) => event.startTick));
  return strikes.map((strike) => (endOf(strike) > firstPushed ? { ...strike, durationTicks: firstPushed - strike.startTick } : strike));
}

export interface NumbersWritten {
  write: NotesWrite;
  told: string;
}

export function numbersWrite(project: ProjectView, asked: FromNumbersAsked): Checked<NumbersWritten> {
  const key = keyOf(project, asked.key);
  if ("refusal" in key) return key;
  const meter = meterOf(project);
  const read = fromNumbers(asked.chart, key.request.tonic, beatsPerBarOf(meter));
  if ("refused" in read) return invalidInput(`${read.refused}.`);
  const endBar = asked.startBar + read.chart.length - 1;
  if (endBar > project.lengthBars) {
    return invalidInput(`the chart has ${read.chart.length} bars, so from bar ${asked.startBar} it runs to bar ${endBar}, past the song's end at bar ${project.lengthBars}; make the song longer with set_project first.`);
  }
  const span = barSpanIn(project, { track: asked.track, startBar: asked.startBar, endBar });
  if ("refusal" in span) return span;
  const { track } = span.request;
  const onTrack = project.notes.filter((note) => note.trackId === track.id);
  const edges = edgesOf(onTrack, span.request, read.chart, meter);
  const strikes = endedBeforePushes(strikesOf(read.chart, span.request.fromTick, edges.cutAt, meter), edges.pushedOut, span.request.toTick);
  const lines = voicedLines(strikes, chordBefore(onTrack, span.request.fromTick, meter), meter);
  if (!lines) return invalidInput(noVoicingFits("the chords"));
  const replaced = new Set([...edges.removed, ...edges.cut].flatMap((event) => event.notes));
  const writeSpan = { ...span.request, fromTick: edges.writeFrom, startBar: edges.writeFrom / meter.ticksPerBar + 1 };
  const kept = keptLines(onTrack, writeSpan, replaced, meter);
  const summary = `From numbers in ${rootName(key.request.tonic)}: ${cardLine(read.chart)}`;
  const pushNote = edges.pushIntoTheStart ? [`The push into bar ${asked.startBar} is written on its bar line: start the chart a bar earlier to hear it early.`] : [];
  return {
    request: {
      write: { track: track.name, startBar: writeSpan.startBar, endBar, notes: [...kept, ...cutLines(edges.cut, edges.cutAt, meter), ...lines].join("\n"), variation: null, summary },
      told: [`Proposed on ${track.name}, bars ${asked.startBar} to ${endBar}:`, chartNamed(read.chart), ...pushNote].join("\n"),
    },
  };
}
