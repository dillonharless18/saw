import { highest, lowest } from "./extent";
import type { Meter, NoteLike } from "./geometry";

export type { Meter };

export const NOTE_NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

export function pitchName(pitch: number): string {
  return `${NOTE_NAMES[pitch % 12]}${Math.floor(pitch / 12) - 1}`;
}

export const TICKS_PER_QUARTER = 960;
const TICKS_PER_WHOLE = TICKS_PER_QUARTER * 4;
const NOTE_VALUES = [1, 2, 4, 8, 16, 32, 64];

function nameAsValue(ticks: number, value: number): string | null {
  const plain = TICKS_PER_WHOLE / value;
  if (ticks === plain) return `1/${value}`;
  if (ticks * 2 === plain * 3) return `1/${value}.`;
  if (ticks * 3 === plain * 2) return `1/${value}t`;
  return null;
}

export function lengthName(ticks: number): string {
  const named = NOTE_VALUES.map((value) => nameAsValue(ticks, value)).find((name) => name !== null);
  return named ?? `${ticks}tk`;
}

export const barOf = (tick: number, meter: Pick<Meter, "ticksPerBar">) => Math.floor(tick / meter.ticksPerBar) + 1;

export function positionText(tick: number, meter: Meter): string {
  const inBar = tick % meter.ticksPerBar;
  const beat = Math.floor(inBar / meter.ticksPerBeat) + 1;
  const inBeat = inBar % meter.ticksPerBeat;
  return `${barOf(tick, meter)}.${beat}.${String(inBeat).padStart(3, "0")}`;
}

export type PositionTyped = { tick: number } | { refused: string };

const POSITION_TYPED = /^(\d+)(?:\.(\d+)(?:\.(\d+))?)?$/;

const typedPart = (part: string | undefined, absent: number) => (part === undefined ? absent : Number(part));

function placeInMeter(bar: number, beat: number, inBeat: number, meter: Meter): PositionTyped {
  const beatsPerBar = meter.ticksPerBar / meter.ticksPerBeat;
  if (bar < 1) return { refused: "Bars start at 1." };
  if (beat < 1 || beat > beatsPerBar) return { refused: `A bar has beats 1 to ${beatsPerBar}.` };
  if (inBeat >= meter.ticksPerBeat) return { refused: `A beat has ticks 000 to ${meter.ticksPerBeat - 1}.` };
  return { tick: (bar - 1) * meter.ticksPerBar + (beat - 1) * meter.ticksPerBeat + inBeat };
}

export function positionTyped(text: string, meter: Meter, lengthTicks: number): PositionTyped {
  const parts = POSITION_TYPED.exec(text.trim());
  if (!parts) return { refused: `\u201c${text.trim()}\u201d isn't a position: type bar.beat.tick, like 3.2.000.` };
  const placed = placeInMeter(Number(parts[1]), typedPart(parts[2], 1), typedPart(parts[3], 0), meter);
  if ("tick" in placed && placed.tick > lengthTicks) return { refused: `The song ends at ${positionText(lengthTicks, meter)}.` };
  return placed;
}

export function noteText(
  note: NoteLike,
  meter: Meter,
  pads: readonly { pitch: number; name: string }[] | null = null,
): string {
  const name = pads?.find((pad) => pad.pitch === note.pitch)?.name ?? pitchName(note.pitch);
  return `${name} · ${positionText(note.startTick, meter)} · ${lengthName(note.durationTicks)}`;
}

export function spanText(notes: readonly NoteLike[], meter: Meter): string {
  const bars = notes.map((n) => barOf(n.startTick, meter));
  return barsText(lowest(bars), highest(bars));
}

export function barsText(first: number, last: number): string {
  return first === last ? `bar ${first}` : `bars ${first} to ${last}`;
}
