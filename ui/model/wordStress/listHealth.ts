import type { StressListCause, StressListTrouble } from "../../bridge";

export const CHECKS_IN_A_ROW_BEFORE_A_WAY_BACK = 3;
export const START_NEW_LIST = "Start a new list";
export const SHOW_IN_FINDER = "Show in Finder";

export type ListSeen = StressListTrouble | "read" | "kept";

export const isTrouble = (seen: ListSeen): seen is StressListTrouble => typeof seen === "object";

export type ListAction = { type: "startNew" } | { type: "showInFinder"; path: string };

export interface ListNotice {
  words: string;
  action: ListAction | null;
}

export interface ListHealth {
  toldOf: readonly StressListCause[];
  failing: StressListCause | null;
  inARow: number;
}

export const NO_TROUBLE_YET: ListHealth = { toldOf: [], failing: null, inARow: 0 };

export const atRest = (health: ListHealth): ListHealth => ({ ...health, failing: null, inARow: 0 });

const stillUnproven = (health: ListHealth, seen: "read" | "kept"): boolean => seen === "read" && health.failing === "unwritable";

export const healthAfter = (health: ListHealth, seen: ListSeen): ListHealth => {
  if (!isTrouble(seen)) return stillUnproven(health, seen) ? health : atRest(health);
  return {
    toldOf: health.toldOf.includes(seen.cause) ? health.toldOf : [...health.toldOf, seen.cause],
    failing: seen.cause,
    inARow: health.failing === seen.cause ? health.inARow + 1 : 1,
  };
};

const WHAT_THE_LIST_IS = "SAW keeps a list of how Claude said to stress the words its dictionaries don't know, so a lyric check asks only once.";
const ASKS_AGAIN = "each lyric check asks Claude again";
const UNTIL_PUT_RIGHT = `Until that's put right, ${ASKS_AGAIN}.`;

const cannot = (verb: string, again: boolean): string => (again ? `It still can't ${verb} that list` : `It can't ${verb} that list now`);

interface CauseWording {
  wrong(trouble: StressListTrouble, again: boolean): string;
  next(trouble: StressListTrouble, again: boolean): string;
  wayBack(trouble: StressListTrouble): ListAction | null;
}

const NO_WAY_BACK = (): null => null;

const WORDING: Record<StressListCause, CauseWording> = {
  damaged: {
    wrong: ({ why }, again) => `${cannot("read", again)}: ${why}.`,
    next: (_, again) =>
      again ? `“${START_NEW_LIST}” keeps that file under a new name, deletes nothing, and begins an empty list, which fills again as lyric checks ask Claude.` : UNTIL_PUT_RIGHT,
    wayBack: () => ({ type: "startNew" }),
  },
  newer: {
    wrong: ({ why }, again) => `${cannot("use", again)}: ${why}, and this one leaves it as it is.`,
    next: () => `Until you update SAW, ${ASKS_AGAIN}.`,
    wayBack: NO_WAY_BACK,
  },
  unwritable: {
    wrong: ({ why }, again) => `${cannot("save to", again)}: ${why}.`,
    next: ({ file }, again) => (again ? `SAW can't put that right itself. The list is at ${file}, and ${ASKS_AGAIN} meanwhile.` : UNTIL_PUT_RIGHT),
    wayBack: ({ inFinder }) => (inFinder === null ? null : { type: "showInFinder", path: inFinder }),
  },
  no_folder: {
    wrong: (_, again) => `It ${again ? "still " : ""}can't find its own folder, where that list is kept. Check that SAW was opened from your own Mac account, then try again.`,
    next: () => `Until then, ${ASKS_AGAIN}.`,
    wayBack: NO_WAY_BACK,
  },
};

export const listNotice = (trouble: StressListTrouble, inARow: number): ListNotice => {
  const again = inARow >= CHECKS_IN_A_ROW_BEFORE_A_WAY_BACK;
  const { wrong, next, wayBack } = WORDING[trouble.cause];
  return {
    words: `${WHAT_THE_LIST_IS} ${wrong(trouble, again)} ${next(trouble, again)}`,
    action: again ? wayBack(trouble) : null,
  };
};

export const noticeDue = (before: ListHealth, trouble: StressListTrouble): ListNotice | null => {
  const { inARow } = healthAfter(before, trouble);
  const notice = listNotice(trouble, inARow);
  const firstOfItsCause = !before.toldOf.includes(trouble.cause);
  const comesBack = inARow === CHECKS_IN_A_ROW_BEFORE_A_WAY_BACK || (inARow > CHECKS_IN_A_ROW_BEFORE_A_WAY_BACK && notice.action !== null);
  return firstOfItsCause || comesBack ? notice : null;
};

export const actionLabel = (action: ListAction): string => (action.type === "startNew" ? START_NEW_LIST : SHOW_IN_FINDER);

export const newListStarted = (keptAs: string | null): string =>
  keptAs === null ? "SAW can read its list again, so nothing was changed." : `SAW started a new list. The damaged file is kept beside it as ${keptAs}.`;

export const newListNotStarted = (why: string): string => `A new list was not started: ${why}.`;
