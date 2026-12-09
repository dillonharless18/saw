import type { PeaksView, Tick, WaveformSource } from "../bridge";
import { overlap, tickSpan, type TickRange, type TimeAxis } from "./geometry";

export interface HeardAudio {
  startTick: Tick;
  endTick: Tick;
  waveform: WaveformSource;
}

export interface WaveformColumn {
  x: number;
  low: number;
  high: number;
}

const ROUNDING_SLACK = 1e-9;

const tickAtPixel = (x: number, axis: TimeAxis) => axis.startTick + (x / axis.width) * (axis.endTick - axis.startTick);

function pixelsAcross(shown: TickRange, axis: TimeAxis): number[] {
  const { x, width } = tickSpan(shown, axis);
  const first = Math.max(0, Math.floor(x));
  const last = Math.min(Math.ceil(axis.width), Math.ceil(x + width));
  return Array.from({ length: Math.max(0, last - first) }, (_, index) => first + index);
}

interface PeakSpan {
  first: number;
  end: number;
}

const NOTHING_HERE = "nothing of the file here";
const PAST_THE_FILE = "past the file";

type OutsideTheFile = typeof NOTHING_HERE | typeof PAST_THE_FILE;

function peaksUnder(ticks: TickRange, clip: HeardAudio, peaks: PeaksView): PeakSpan | OutsideTheFile {
  const { firstFrame, endFrame, framesATick, rate } = clip.waveform;
  const frameAt = (tick: number) => Math.min(endFrame, firstFrame + (tick - clip.startTick) * framesATick);
  const peakAt = (frame: number) => (frame * peaks.peaksASecond) / rate;
  const [startFrame, stopFrame] = [frameAt(ticks.startTick), frameAt(ticks.endTick)];
  if (startFrame >= endFrame) return PAST_THE_FILE;
  if (stopFrame <= 0) return NOTHING_HERE;
  const first = Math.floor(peakAt(Math.max(0, startFrame)) + ROUNDING_SLACK);
  if (first >= peaks.highs.length) return PAST_THE_FILE;
  const end = Math.min(peaks.highs.length, Math.max(first + 1, Math.ceil(peakAt(stopFrame) - ROUNDING_SLACK)));
  return { first, end };
}

function columnAt(x: number, shown: TickRange, clip: HeardAudio, peaks: PeaksView, axis: TimeAxis): WaveformColumn | OutsideTheFile {
  const under = overlap({ startTick: tickAtPixel(x, axis), endTick: tickAtPixel(x + 1, axis) }, shown);
  const span = under ? peaksUnder(under, clip, peaks) : NOTHING_HERE;
  return typeof span === "string" ? span : { x, ...reachOver(span, peaks) };
}

function reachOver({ first, end }: PeakSpan, peaks: PeaksView): Omit<WaveformColumn, "x"> {
  let low = peaks.lows[first];
  let high = peaks.highs[first];
  for (let index = first + 1; index < end; index += 1) {
    low = Math.min(low, peaks.lows[index]);
    high = Math.max(high, peaks.highs[index]);
  }
  return { low, high };
}

export function waveformColumns(clip: HeardAudio, peaks: PeaksView, axis: TimeAxis): WaveformColumn[] {
  const shown = overlap(clip, axis);
  if (!shown) return [];
  const columns: WaveformColumn[] = [];
  for (const x of pixelsAcross(shown, axis)) {
    const column = columnAt(x, shown, clip, peaks, axis);
    if (column === PAST_THE_FILE) break;
    if (column !== NOTHING_HERE) columns.push(column);
  }
  return columns;
}

export const waveformPath = (columns: readonly WaveformColumn[], left: number): string =>
  columns.map(({ x, low, high }) => `M${x - left + 0.5} ${-high}V${-low}`).join("");
