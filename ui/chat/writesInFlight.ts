export interface WritesInFlight {
  started: number;
  latestAnswered: number;
  stillOpen: number;
  writeWhatWaitedOnceNoneOpen: boolean;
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

export function whatWaitedWaitsForTheOpenWrites(writes: WritesInFlight): WritesInFlight {
  return { ...writes, writeWhatWaitedOnceNoneOpen: true };
}
