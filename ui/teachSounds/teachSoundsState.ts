export const TEACH_YOUR_SOUNDS = "Teach Your Sounds";
export const OPENS_TEACH_YOUR_SOUNDS = `${TEACH_YOUR_SOUNDS}…`;

export interface TeachSoundsWindow {
  raised: number;
  take: number | null;
  taughtOnTheTake: boolean;
  asking: boolean;
}

export type TeachSoundsWindowNow = TeachSoundsWindow | null;

const SHUT_RAISED = 0;
const NO_TAKE_YET = 0;

const raisedFrom = (now: TeachSoundsWindowNow) => (now?.raised ?? SHUT_RAISED) + 1;

export function opened(now: TeachSoundsWindowNow): TeachSoundsWindow {
  return { take: null, taughtOnTheTake: false, asking: false, ...now, raised: raisedFrom(now) };
}

export function openedOnTheTake(now: TeachSoundsWindowNow): TeachSoundsWindow {
  return { raised: raisedFrom(now), take: (now?.take ?? NO_TAKE_YET) + 1, taughtOnTheTake: false, asking: false };
}

export function taughtOnTheTake(now: TeachSoundsWindowNow): TeachSoundsWindowNow {
  return now === null || now.take === null ? now : { ...now, taughtOnTheTake: true };
}

export function askedToClose(now: TeachSoundsWindowNow): TeachSoundsWindowNow {
  return now?.taughtOnTheTake ? { ...now, asking: true } : null;
}

export function backInTheWindow(now: TeachSoundsWindowNow): TeachSoundsWindowNow {
  return now?.asking ? { ...now, asking: false, raised: now.raised + 1 } : now;
}

export function answered(now: TeachSoundsWindowNow): TeachSoundsWindowNow {
  return now?.asking ? null : now;
}
