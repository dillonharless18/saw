import { BASS_OF_ITS_OWN, bassFits, chordName, qualityOf, type Chord } from "./chords";
import { pitchClassOf, type PitchClass } from "./pitches";

export type Sounding = { chord: Chord } | { noChord: true } | { unnamed: string };

export interface Charted {
  sounding: Sounding;
  beats: number;
  push: boolean;
  diamond: boolean;
}

export type ChartBar = readonly Charted[];
export type Chart = readonly ChartBar[];

type NumberRead = { chord: Chord } | { refused: string };
type ChartRead = { chart: Chart } | { refused: string };

const DEGREE_NAMES = ["1", "b2", "2", "b3", "3", "4", "#4", "5", "b6", "6", "b7", "7"];
const MAJOR_SCALE = [0, 2, 4, 5, 7, 9, 11];
const ACCIDENTALS: Readonly<Record<string, number>> = { "": 0, b: -1, "#": 1 };
const NUMBER = /^([b#]?)([1-7])(.*?)(?:\/([b#]?)([1-7]))?$/;
const SLOT = /^(\^?)(<?)([^<>.]*)(>?)(\.*)$/;
const TOKENS = /\([^()]*\)|[^\s()]+|[()]/g;
const NO_CHORD = "NC";
const UNNAMED = "?";
const BAR_LINE = "|";
const BARS_PER_LINE = 4;
const PUSH = "^";
const BEAT_DOT = ".";
const NUMBER_EXAMPLES = "such as 1, 6m, b7, 4/1, 2m7 or #4m7b5";

const degreeName = (pitchClass: PitchClass, tonic: PitchClass) => DEGREE_NAMES[pitchClassOf(pitchClass - tonic)];

export function numberOf(chord: Chord, tonic: PitchClass): string {
  const bass = chord.bass === null || chord.bass === chord.root ? "" : `/${degreeName(chord.bass, tonic)}`;
  return `${degreeName(chord.root, tonic)}${chord.quality.suffix}${bass}`;
}

const degreeOf = (accidental: string, degree: string, tonic: PitchClass): PitchClass => pitchClassOf(tonic + MAJOR_SCALE[Number(degree) - 1] + ACCIDENTALS[accidental]);

export function chordOfNumber(text: string, tonic: PitchClass): NumberRead {
  const parts = NUMBER.exec(text);
  const quality = parts && qualityOf(parts[3]);
  if (!parts || !quality) return { refused: `"${text}" isn't a number chord, ${NUMBER_EXAMPLES}` };
  const chord = { root: degreeOf(parts[1], parts[2], tonic), quality, bass: parts[5] ? degreeOf(parts[4], parts[5], tonic) : null };
  if (!bassFits(chord)) return { refused: `in ${text} the bass is not in the chord; ${BASS_OF_ITS_OWN}` };
  return { chord };
}

const soundingText = (sounding: Sounding, name: (chord: Chord) => string) => ("chord" in sounding ? name(sounding.chord) : "noChord" in sounding ? NO_CHORD : UNNAMED);

function slotText(slot: Charted, name: (chord: Chord) => string, dots: string): string {
  const shown = soundingText(slot.sounding, name);
  return `${slot.push ? PUSH : ""}${slot.diamond ? `<${shown}>` : shown}${dots}`;
}

function barText(bar: ChartBar, name: (chord: Chord) => string): string {
  if (bar.length === 1) return slotText(bar[0], name, "");
  const even = bar.every((slot) => slot.beats === bar[0].beats);
  return `(${bar.map((slot) => slotText(slot, name, even ? "" : BEAT_DOT.repeat(slot.beats))).join(" ")})`;
}

function chartText(chart: Chart, name: (chord: Chord) => string): string {
  const lines: string[] = [];
  for (let at = 0; at < chart.length; at += BARS_PER_LINE) {
    lines.push(chart.slice(at, at + BARS_PER_LINE).map((bar) => barText(bar, name)).join(" "));
  }
  return lines.join("\n");
}

export const toNumbers = (chart: Chart, tonic: PitchClass): string => chartText(chart, (chord) => numberOf(chord, tonic));

export const chartNamed = (chart: Chart): string => chartText(chart, chordName);

interface SlotRead {
  slot: Omit<Charted, "beats">;
  dots: number;
}

type Read<T> = { read: T } | { refused: string };

function soundingOfText(text: string, tonic: PitchClass): Read<Sounding> {
  if (text === NO_CHORD) return { read: { noChord: true } };
  const found = chordOfNumber(text, tonic);
  return "refused" in found ? found : { read: { chord: found.chord } };
}

function slotOf(token: string, tonic: PitchClass): Read<SlotRead> {
  const parts = SLOT.exec(token);
  if (!parts || parts[2].length !== parts[4].length) return { refused: `"${token}" isn't a chart mark: a diamond is <1>, a push ^4` };
  const sounding = soundingOfText(parts[3], tonic);
  if ("refused" in sounding) return sounding;
  return { read: { slot: { sounding: sounding.read, push: parts[1] === PUSH, diamond: parts[2] !== "" }, dots: parts[5].length } };
}

function beatsOf(reads: readonly SlotRead[], token: string, beatsPerBar: number): Read<number[]> {
  const dotted = reads.filter((each) => each.dots > 0).length;
  if (dotted === 0) {
    if (beatsPerBar % reads.length !== 0) return { refused: `${token} can't share ${beatsPerBar} beats evenly among ${reads.length} chords; give each chord's beats with dots, such as (1... 4.)` };
    return { read: reads.map(() => beatsPerBar / reads.length) };
  }
  if (dotted < reads.length) return { refused: `in ${token} give every chord its beats with dots, or none of them` };
  const total = reads.reduce((sum, each) => sum + each.dots, 0);
  if (total !== beatsPerBar) return { refused: `the dots in ${token} count ${total} beats, but a bar has ${beatsPerBar} beats` };
  return { read: reads.map((each) => each.dots) };
}

function everyRead<T, U>(items: readonly T[], read: (item: T) => Read<U>): Read<U[]> {
  const reads: U[] = [];
  for (const item of items) {
    const each = read(item);
    if ("refused" in each) return each;
    reads.push(each.read);
  }
  return { read: reads };
}

function wholeBar(token: string, tonic: PitchClass, beatsPerBar: number): Read<ChartBar> {
  const read = slotOf(token, tonic);
  if ("refused" in read) return read;
  if (read.read.dots > 0) return { refused: `"${token}": dots count beats only inside a bracketed bar, such as (1... 4.)` };
  return { read: [{ ...read.read.slot, beats: beatsPerBar }] };
}

function splitBar(token: string, tonic: PitchClass, beatsPerBar: number): Read<ChartBar> {
  const slots = token.slice(1, -1).split(/\s+/).filter((each) => each !== "");
  const reads = everyRead(slots, (slot) => slotOf(slot, tonic));
  if ("refused" in reads) return reads;
  if (reads.read.length === 0) return { refused: "() is an empty bar; write NC for a bar with no chord" };
  const beats = beatsOf(reads.read, token, beatsPerBar);
  if ("refused" in beats) return beats;
  return { read: reads.read.map((each, at) => ({ ...each.slot, beats: beats.read[at] })) };
}

const isSplitBar = (token: string) => token.startsWith("(");

const barOf = (token: string, tonic: PitchClass, beatsPerBar: number): Read<ChartBar> => (isSplitBar(token) ? splitBar(token, tonic, beatsPerBar) : wholeBar(token, tonic, beatsPerBar));

const isLoneBracket = (token: string) => token === "(" || token === ")";

const LONE_BRACKET: Read<ChartBar> = { refused: "a bracket in the chart is left open; a split bar is written (1 4)" };

export function fromNumbers(text: string, tonic: PitchClass, beatsPerBar: number): ChartRead {
  const tokens = (text.match(TOKENS) ?? []).filter((token) => token !== BAR_LINE);
  if (tokens.length === 0) return { refused: `the chart is empty; write one number per bar, ${NUMBER_EXAMPLES}` };
  const bars = everyRead(tokens, (token) => (isLoneBracket(token) ? LONE_BRACKET : barOf(token, tonic, beatsPerBar)));
  return "refused" in bars ? bars : { chart: bars.read };
}
