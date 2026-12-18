import { OCTAVE, type Pitch, type PitchClass } from "../voicing/pitches";
import type { Key } from "../voicing/rewrites";
import { writtenAs } from "./degrees";
import type { DegreeName, Schema } from "./schemata";

export const STYLES = ["held", "beats", "eighths"] as const;

export type Style = (typeof STYLES)[number];

export interface Range {
  lowest: Pitch;
  highest: Pitch;
}

export interface Placed {
  pitch: Pitch;
  startTick: number;
  durationTicks: number;
}

export interface Realised {
  melody: Placed[];
  bass: Placed[];
  stages: { melody: Pitch; bass: Pitch }[];
}

export interface Realising {
  schema: Schema;
  key: Key;
  beats: number;
  ticksPerBeat: number;
  style: Style;
  ranges: { melody: Range; bass: Range };
  oneTrack: boolean;
}

const MIDDLE_C = 60;
const OCTAVES_TRIED = 10;
const HALF = 2;

const writtenLine = (key: Key, degrees: readonly DegreeName[]): PitchClass[] => degrees.map((degree, at) => writtenAs(key, degree, degrees[at + 1] ?? null));

function contourOf(pitchClasses: readonly PitchClass[]): Pitch[] {
  const line: Pitch[] = [MIDDLE_C + pitchClasses[0]];
  for (const pitchClass of pitchClasses.slice(1)) {
    const from = line[line.length - 1];
    const below = from - ((from - pitchClass + OCTAVE * OCTAVE) % OCTAVE);
    const above = below + OCTAVE;
    const tie = above - from === from - below;
    const nearer = tie ? Math.abs(above - line[0]) < Math.abs(below - line[0]) : above - from < from - below;
    line.push(nearer ? above : below);
  }
  return line;
}

const shifted = (line: readonly Pitch[], octaves: number) => line.map((pitch) => pitch + octaves * OCTAVE);

const outside = (line: readonly Pitch[], { lowest, highest }: Range) => line.filter((pitch) => pitch < lowest || pitch > highest).length;

const middleOf = (line: readonly Pitch[]) => (Math.min(...line) + Math.max(...line)) / HALF;

const offCentre = (line: readonly Pitch[], range: Range) => Math.abs(middleOf(line) - (range.lowest + range.highest) / HALF);

type Placing = "centred" | "lowest" | "highest";

function foldedInto({ lowest, highest }: Range) {
  return (pitch: Pitch): Pitch => {
    if (pitch < lowest) return pitch + Math.ceil((lowest - pitch) / OCTAVE) * OCTAVE;
    if (pitch > highest) return pitch - Math.ceil((pitch - highest) / OCTAVE) * OCTAVE;
    return pitch;
  };
}

function placed(line: readonly Pitch[], range: Range, placing: Placing): Pitch[] {
  return octavePlaced(line, range, placing).map(foldedInto(range));
}

function octavePlaced(line: readonly Pitch[], range: Range, placing: Placing): Pitch[] {
  const tried = Array.from({ length: OCTAVES_TRIED * 2 + 1 }, (_, at) => shifted(line, at - OCTAVES_TRIED));
  const leastOutside = Math.min(...tried.map((each) => outside(each, range)));
  const best = tried.filter((each) => outside(each, range) === leastOutside);
  if (placing === "lowest") return best[0];
  if (placing === "highest") return best[best.length - 1];
  return best.reduce((kept, each) => (offCentre(each, range) < offCentre(kept, range) ? each : kept));
}

export const stageStarts = (stages: number, beats: number): number[] => Array.from({ length: stages + 1 }, (_, at) => Math.floor((at * beats) / stages));

function struck(pitch: Pitch, fromTick: number, toTick: number, every: number): Placed[] {
  const notes: Placed[] = [];
  for (let tick = fromTick; tick < toTick; tick += every) notes.push({ pitch, startTick: tick, durationTicks: Math.min(every, toTick - tick) });
  return notes;
}

const bassEvery = (style: Style, ticksPerBeat: number, stageTicks: number) =>
  style === "held" ? stageTicks : style === "beats" ? ticksPerBeat : Math.max(1, Math.floor(ticksPerBeat / HALF));

export function realiseSchema({ schema, key, beats, ticksPerBeat, style, ranges, oneTrack }: Realising): Realised {
  const melodyLine = placed(contourOf(writtenLine(key, schema.stages.map((stage) => stage.melody))), ranges.melody, oneTrack ? "highest" : "centred");
  const bassLine = placed(contourOf(writtenLine(key, schema.stages.map((stage) => stage.bass))), ranges.bass, oneTrack ? "lowest" : "centred");
  const starts = stageStarts(schema.stages.length, beats).map((beat) => beat * ticksPerBeat);
  const spans = schema.stages.map((_, at) => ({ from: starts[at], to: starts[at + 1] }));
  return {
    melody: spans.map(({ from, to }, at) => ({ pitch: melodyLine[at], startTick: from, durationTicks: to - from })),
    bass: spans.flatMap(({ from, to }, at) => struck(bassLine[at], from, to, bassEvery(style, ticksPerBeat, to - from))),
    stages: spans.map((_, at) => ({ melody: melodyLine[at], bass: bassLine[at] })),
  };
}
