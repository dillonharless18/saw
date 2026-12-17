import type { NotesWrite, NoteView, ProjectView } from "../../bridge";
import { pitchName, positionText, type Meter } from "../../pianoRoll/noteText";
import { barSpanIn, type Bars, type TrackBars } from "../barRange";
import { invalidInput, type Checked } from "../toolRequests";
import { chordName, fourTones, rootName, type Chord } from "./chords";
import { isKeyAsked, KEY_REFUSAL, keyOf } from "./keys";
import { chartNamed, fromNumbers, toNumbers, type Chart, type ChartBar, type Charted, type Sounding } from "./nashville";
import type { Pitch } from "./pitches";
import { barsAsked, capped, chordsHeard, eventName, keptLines, meterOf, noteLine, type ChordEvent } from "./voiceChordsRun";
import { firstVoicing, nextVoicing, type Choices } from "./voiceLead";
import { DEFAULT_RANGES } from "./voicings";

const WRITTEN_VELOCITY = 80;
const MOST_UNNAMED_TOLD = 24;
const MOST_BARS_ON_THE_CARD = 16;
const CHOICES: Choices = { instrument: "any", range: DEFAULT_RANGES.any, fits: () => true };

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
const halfBeatOf = (meter: Meter) => meter.ticksPerBeat / 2;
const barLineAfter = (tick: number, meter: Meter) => Math.ceil(tick / meter.ticksPerBar) * meter.ticksPerBar;

interface Ruling {
  event: ChordEvent;
  from: number;
  until: number;
  push: boolean;
}

function startOf(event: ChordEvent, meter: Meter): { from: number; push: boolean } {
  const barLine = barLineAfter(event.startTick, meter);
  const early = barLine - event.startTick;
  if (early > 0 && early <= halfBeatOf(meter) && event.startTick + event.durationTicks > barLine) return { from: barLine, push: true };
  return { from: Math.round(event.startTick / meter.ticksPerBeat) * meter.ticksPerBeat, push: false };
}

function rulings(heard: readonly ChordEvent[], meter: Meter): Ruling[] {
  const started = heard.map((event) => ({ event, ...startOf(event, meter) }));
  return started.map((each, at) => {
    const next = started.slice(at + 1).find((other) => other.from > each.from);
    const ringsTo = barLineAfter(each.event.startTick + each.event.durationTicks, meter);
    return { ...each, until: Math.min(next?.from ?? Infinity, ringsTo) };
  });
}

const soundingOf = (event: ChordEvent): Sounding => (event.chord ? { chord: event.chord } : { unnamed: eventName(event) });
const sameSounding = (one: Sounding, other: Sounding) =>
  "chord" in one && "chord" in other ? chordName(one.chord) === chordName(other.chord) : "noChord" in one ? "noChord" in other : "unnamed" in one && "unnamed" in other && one.unnamed === other.unnamed;

function barOf(barStart: number, ruled: readonly Ruling[], meter: Meter): ChartBar {
  const slots: Charted[] = [];
  for (let beat = 0; beat < beatsPerBarOf(meter); beat += 1) {
    const tick = barStart + beat * meter.ticksPerBeat;
    const ruling = [...ruled].reverse().find((each) => each.from <= tick && tick < each.until);
    const sounding: Sounding = ruling ? soundingOf(ruling.event) : { noChord: true };
    const push = ruling !== undefined && ruling.push && ruling.from === tick;
    const last = slots.at(-1);
    if (last && !push && sameSounding(last.sounding, sounding)) slots[slots.length - 1] = { ...last, beats: last.beats + 1 };
    else slots.push({ sounding, beats: 1, push, diamond: false });
  }
  return slots;
}

export function chartOfTrack(onTrack: readonly NoteView[], span: Pick<TrackBars, "fromTick" | "toTick">, meter: Meter): { chart: Chart; heard: ChordEvent[] } {
  const heard = chordsHeard(onTrack, { fromTick: span.fromTick - halfBeatOf(meter), toTick: span.toTick });
  const ruled = rulings(heard, meter).filter((each) => each.from >= span.fromTick);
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
  if (heard.length === 0) return { request: `No chords (three or more different notes struck together) on ${where}.` };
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

function strikesOf(chart: Chart, fromTick: number, meter: Meter): { strikes: Strike[]; pushIntoTheStart: boolean } {
  const strikes: Strike[] = [];
  let tick = fromTick;
  let pushIntoTheStart = false;
  for (const slot of chart.flat()) {
    const durationTicks = slot.beats * meter.ticksPerBeat;
    if (slot.push && tick === fromTick) pushIntoTheStart = true;
    const early = slot.push && tick > fromTick ? halfBeatOf(meter) : 0;
    const before = strikes.at(-1);
    if (early > 0 && before && before.startTick + before.durationTicks === tick) before.durationTicks -= early;
    if ("chord" in slot.sounding) strikes.push({ startTick: tick - early, durationTicks: durationTicks + early, chord: slot.sounding.chord });
    tick += durationTicks;
  }
  return { strikes, pushIntoTheStart };
}

function voicedLines(strikes: readonly Strike[], before: Pitch[] | null, meter: Meter): string[] | null {
  let previous = before;
  const lines: string[] = [];
  for (const strike of strikes) {
    const toVoice = { tones: fourTones(strike.chord), bass: strike.chord.bass };
    const voicing = previous ? nextVoicing(previous, toVoice, CHOICES) : firstVoicing(toVoice, CHOICES, null);
    if (!voicing) return null;
    previous = voicing.pitches;
    lines.push(...voicing.pitches.map((pitch) => noteLine(strike.startTick, pitch, strike.durationTicks, WRITTEN_VELOCITY, meter)));
  }
  return lines;
}

const chordBefore = (onTrack: readonly NoteView[], fromTick: number, meter: Meter): Pitch[] | null =>
  chordsHeard(onTrack, { fromTick: Math.max(0, fromTick - meter.ticksPerBar), toTick: fromTick }).at(-1)?.played ?? null;

function cardLine(chart: Chart): string {
  const shown = chartNamed(chart.slice(0, MOST_BARS_ON_THE_CARD)).replace(/\n/g, " ");
  return chart.length > MOST_BARS_ON_THE_CARD ? `${shown} …` : shown;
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
  const { strikes, pushIntoTheStart } = strikesOf(read.chart, span.request.fromTick, meter);
  const lines = voicedLines(strikes, chordBefore(onTrack, span.request.fromTick, meter), meter);
  if (!lines) return invalidInput(`no voicing of the chords fits from ${pitchName(CHOICES.range.lowest)} to ${pitchName(CHOICES.range.highest)}.`);
  const replaced = new Set(chordsHeard(onTrack, span.request).flatMap((event) => event.notes));
  const summary = `From numbers in ${rootName(key.request.tonic)}: ${cardLine(read.chart)}`;
  const pushNote = pushIntoTheStart ? [`The push into bar ${asked.startBar} is written on its bar line: start the chart a bar earlier to hear it early.`] : [];
  return {
    request: {
      write: { track: track.name, startBar: asked.startBar, endBar, notes: [...keptLines(onTrack, span.request, replaced, meter), ...lines].join("\n"), variation: null, summary },
      told: [`Proposed on ${track.name}, bars ${asked.startBar} to ${endBar}:`, chartNamed(read.chart), ...pushNote].join("\n"),
    },
  };
}
