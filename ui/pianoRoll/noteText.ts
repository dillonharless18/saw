// How notes are written out for people: the same names for pitch, position
// and length that the Rust core gives Claude (see `notation.rs`), so what you
// read matches what it reads.

import { highest, lowest } from "./extent";
import type { Meter, NoteLike } from "./geometry";

export type { Meter };

/** The 12 notes from C, as they are written everywhere in the app. */
export const NOTE_NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/** A MIDI pitch as a note name with sharps; middle C (60) is C4. */
export function pitchName(pitch: number): string {
  return `${NOTE_NAMES[pitch % 12]}${Math.floor(pitch / 12) - 1}`;
}

/** Ticks per quarter note, as in the core. */
const PPQ = 960;
/** Note values a length can be named as: 1/1 down to 1/64. */
const NOTE_VALUES = [1, 2, 4, 8, 16, 32, 64];

/** A length as a note value (`1/8`, dotted `1/8.`, triplet `1/8t`) when it is exactly one, otherwise ticks (`420tk`). */
export function lengthName(ticks: number): string {
  const whole = PPQ * 4;
  for (const value of NOTE_VALUES) {
    const plain = whole / value;
    if (ticks === plain) return `1/${value}`;
    if (ticks * 2 === plain * 3) return `1/${value}.`;
    if (ticks * 3 === plain * 2) return `1/${value}t`;
  }
  return `${ticks}tk`;
}

/** The bar (from 1) a tick falls in. */
const barOf = (tick: number, meter: Meter) => Math.floor(tick / meter.ticksPerBar) + 1;

/** A tick as `bar.beat.tick`: bar and beat from 1, then ticks into the beat, three digits. */
export function positionText(tick: number, meter: Meter): string {
  const inBar = tick % meter.ticksPerBar;
  const beat = Math.floor(inBar / meter.ticksPerBeat) + 1;
  const inBeat = inBar % meter.ticksPerBeat;
  return `${barOf(tick, meter)}.${beat}.${String(inBeat).padStart(3, "0")}`;
}

/**
 * One note for the header: `C4 · 3.1.000 · 1/16`. On a drum track (with its
 * `pads`) the note is a hit, named by its pad: `kick · 3.1.000 · 1/16`.
 */
export function noteText(
  note: NoteLike,
  meter: Meter,
  pads: readonly { pitch: number; name: string }[] | null = null,
): string {
  const name = pads?.find((pad) => pad.pitch === note.pitch)?.name ?? pitchName(note.pitch);
  return `${name} · ${positionText(note.startTick, meter)} · ${lengthName(note.durationTicks)}`;
}

/** Several notes for the header: the bars they start in, `bar 3` or `bars 2 to 4`. */
export function spanText(notes: readonly NoteLike[], meter: Meter): string {
  const bars = notes.map((n) => barOf(n.startTick, meter));
  const [first, last] = [lowest(bars), highest(bars)];
  return first === last ? `bar ${first}` : `bars ${first} to ${last}`;
}
