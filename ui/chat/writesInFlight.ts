export interface WritesInFlight {
  started: number;
  latestAnswered: number;
  unanswered: number;
  writeWhatWaitedOnceAnswered: boolean;
}

export type Stepped<Said> = [WritesInFlight, Said];

export const NO_WRITES_IN_FLIGHT: WritesInFlight = {
  started: 0,
  latestAnswered: 0,
  unanswered: 0,
  writeWhatWaitedOnceAnswered: false,
};

export function aWriteStarts(writes: WritesInFlight): Stepped<number> {
  const thisWrite = writes.started + 1;
  return [{ ...writes, started: thisWrite, unanswered: writes.unanswered + 1 }, thisWrite];
}

export function aWriteIsAnswered(writes: WritesInFlight, thisWrite: number): Stepped<boolean> {
  if (thisWrite <= writes.latestAnswered) return [writes, false];
  return [{ ...writes, latestAnswered: thisWrite }, true];
}

export function aWriteEnds(writes: WritesInFlight): Stepped<boolean> {
  const unanswered = writes.unanswered - 1;
  if (unanswered > 0 || !writes.writeWhatWaitedOnceAnswered) return [{ ...writes, unanswered }, false];
  return [{ ...writes, unanswered, writeWhatWaitedOnceAnswered: false }, true];
}

export function whatWaitedWaitsForTheAnswers(writes: WritesInFlight): WritesInFlight {
  return { ...writes, writeWhatWaitedOnceAnswered: true };
}
