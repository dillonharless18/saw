import { highest, lowest } from "./extent";
import type { Meter, NoteLike } from "./geometry";

export type { Meter };

export const NOTE_NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

export function pitchName(pitch: number): string {
  return `${NOTE_NAMES[pitch % 12]}${Math.floor(pitch / 12) - 1}`;
}

const TICKS_PER_QUARTER = 960;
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
