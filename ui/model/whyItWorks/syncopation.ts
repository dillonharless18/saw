import type { NoteView } from "../../bridge";
import type { TickSpan } from "./progression";

const SLACK_PER_BEAT = 8;

const nearestBeat = (tick: number, beat: number) => Math.round(tick / beat) * beat;
const beatAfter = (tick: number, beat: number) => Math.ceil(tick / beat) * beat;

export function syncopations(notes: readonly NoteView[], meter: { ticksPerBeat: number }, span: TickSpan): number[] {
  const beat = meter.ticksPerBeat;
  const slack = beat / SLACK_PER_BEAT;
  const onTheBeat = (tick: number) => Math.abs(tick - nearestBeat(tick, beat)) <= slack;
  const struckNear = (tick: number) => notes.some((note) => Math.abs(note.startTick - tick) <= slack);
  const starts = notes
    .filter((note) => note.startTick >= span.fromTick && note.startTick < span.toTick && !onTheBeat(note.startTick))
    .filter((note) => {
      const next = beatAfter(note.startTick, beat);
      return note.startTick + note.durationTicks > next + slack && !struckNear(next);
    })
    .map((note) => note.startTick);
  return [...new Set(starts)].sort((one, other) => one - other);
}
