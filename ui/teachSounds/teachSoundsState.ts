export const TEACH_YOUR_SOUNDS = "Teach Your Sounds";
export const OPENS_TEACH_YOUR_SOUNDS = `${TEACH_YOUR_SOUNDS}…`;

export interface TeachSoundsOpen {
  raised: number;
  take: number | null;
  taughtOnTheTake: boolean;
  asking: boolean;
}

export type TeachSoundsNow = TeachSoundsOpen | null;

const SHUT_RAISED = 0;
const NO_TAKE_YET = 0;

const raisedFrom = (now: TeachSoundsNow) => (now?.raised ?? SHUT_RAISED) + 1;

const onATake = (now: TeachSoundsNow): now is TeachSoundsOpen & { take: number } => now !== null && now.take !== null;

export function opened(now: TeachSoundsNow): TeachSoundsOpen {
  return { take: null, taughtOnTheTake: false, asking: false, ...now, raised: raisedFrom(now) };
}

export function openedOnTheTake(now: TeachSoundsNow): TeachSoundsOpen {
  return { raised: raisedFrom(now), take: (now?.take ?? NO_TAKE_YET) + 1, taughtOnTheTake: now?.taughtOnTheTake ?? false, asking: false };
}

export function taughtWhile(now: TeachSoundsNow, aTakeShows: boolean): TeachSoundsNow {
  return now !== null && aTakeShows ? { ...now, taughtOnTheTake: true } : now;
}

export function takeLookedAtAgain(now: TeachSoundsNow): TeachSoundsNow {
  return onATake(now) ? { ...now, take: now.take + 1 } : now;
}

export function afterATake(now: TeachSoundsNow, { beatboxed }: { beatboxed: boolean }): TeachSoundsNow {
  const looked = takeLookedAtAgain(now);
  return looked !== null && beatboxed ? { ...looked, taughtOnTheTake: false } : looked;
}

export function withNoTakeToShow(now: TeachSoundsNow): TeachSoundsNow {
  return now?.taughtOnTheTake ? { ...now, taughtOnTheTake: false } : now;
}

export function takeToShow(now: TeachSoundsOpen, { recording }: { recording: boolean }): number | null {
  return recording ? null : now.take;
}

export function askedToClose(now: TeachSoundsNow): TeachSoundsNow {
  return now?.taughtOnTheTake ? { ...now, asking: true } : null;
}

export function backInTheWindow(now: TeachSoundsNow): TeachSoundsNow {
  return now?.asking ? { ...now, asking: false, raised: now.raised + 1 } : now;
}

export function answered(now: TeachSoundsNow): TeachSoundsNow {
  return now?.asking ? null : now;
}
