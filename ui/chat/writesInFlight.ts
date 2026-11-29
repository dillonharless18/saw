import type { WhenToWriteWhatWaited } from "./waitingForMusicSave";

export interface WritesInFlight {
  readonly started: number;
  readonly latestAnswered: number;
  readonly stillOpen: number;
  readonly writeWhatWaitedOnceNoneOpen: boolean;
}

export type Stepped<Said> = [WritesInFlight, Said];

export const NO_WRITES_IN_FLIGHT: WritesInFlight = {
  started: 0,
  latestAnswered: 0,
  stillOpen: 0,
  writeWhatWaitedOnceNoneOpen: false,
};

export function aWriteStarts(writes: WritesInFlight): Stepped<number> {
  const thisWrite = writes.started + 1;
  return [{ ...writes, started: thisWrite, stillOpen: writes.stillOpen + 1 }, thisWrite];
}

export function aWriteIsAnswered(writes: WritesInFlight, thisWrite: number): Stepped<boolean> {
  if (thisWrite <= writes.latestAnswered) return [writes, false];
  return [{ ...writes, latestAnswered: thisWrite }, true];
}

export function aWriteEnds(writes: WritesInFlight): Stepped<boolean> {
  const stillOpen = writes.stillOpen - 1;
  if (stillOpen > 0 || !writes.writeWhatWaitedOnceNoneOpen) return [{ ...writes, stillOpen }, false];
  return [{ ...writes, stillOpen, writeWhatWaitedOnceNoneOpen: false }, true];
}

export function whatWaitedIsDue(writes: WritesInFlight, when: WhenToWriteWhatWaited): Stepped<boolean> {
  if (when === "onceAnswered") return [{ ...writes, writeWhatWaitedOnceNoneOpen: true }, false];
  return [writes, when === "now"];
}
