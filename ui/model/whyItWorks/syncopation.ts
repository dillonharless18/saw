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
  const heldOver = (note: NoteView) => {
    const next = beatAfter(note.startTick, beat);
    return !onTheBeat(note.startTick) && note.startTick + note.durationTicks > next + slack && !struckNear(next);
  };
  const onsets = [...new Set(notes.map((note) => note.startTick))].sort((one, other) => one - other);
  const pushed = new Set(notes.filter(heldOver).map((note) => note.startTick));
  const inARun = (tick: number, at: number) => pushed.has(tick) && (pushed.has(onsets[at - 1]) || pushed.has(onsets[at + 1]));
  return onsets.filter((tick, at) => inARun(tick, at) && tick >= span.fromTick && tick < span.toTick);
}
