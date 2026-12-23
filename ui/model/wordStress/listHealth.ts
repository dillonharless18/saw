import type { StressListCause, StressListTrouble } from "../../bridge";

export const CHECKS_IN_A_ROW_BEFORE_A_WAY_BACK = 3;
export const START_NEW_LIST = "Start a new list";
export const SHOW_IN_FINDER = "Show in Finder";

export type ListAction = { type: "startNew" } | { type: "showInFinder"; path: string };

export interface ListNotice {
  words: string;
  action: ListAction | null;
}

export interface ListHealth {
  said: readonly StressListCause[];
  failing: StressListCause | null;
  inARow: number;
}

export const NO_TROUBLE_YET: ListHealth = { said: [], failing: null, inARow: 0 };

export const healthAfter = (health: ListHealth, trouble: StressListTrouble | null): ListHealth =>
  trouble === null
    ? { ...health, failing: null, inARow: 0 }
    : {
        said: health.said.includes(trouble.cause) ? health.said : [...health.said, trouble.cause],
        failing: trouble.cause,
        inARow: health.failing === trouble.cause ? health.inARow + 1 : 1,
      };

const WHAT_THE_LIST_IS = "SAW remembers how Claude said to stress the words its dictionaries don't know, so a lyric check asks only once.";
const ASKS_AGAIN = "each lyric check asks Claude again";

const cannot = (verb: string, again: boolean): string => (again ? `It still can't ${verb} that list` : `It can't ${verb} that list now`);

const whatIsWrong = ({ cause, why }: StressListTrouble, again: boolean): string => {
  switch (cause) {
    case "damaged":
      return `${cannot("read", again)}: ${why}.`;
    case "newer":
      return `${cannot("use", again)}: ${why}, and this one leaves it as it is.`;
    case "unwritable":
      return `${cannot("save to", again)}: ${why}.`;
    case "no_folder":
      return `It ${again ? "still " : ""}can't find its own folder, where that list is kept. Check that SAW was opened from your own Mac account, then try again.`;
  }
};

const wayBack = ({ cause, inFinder }: StressListTrouble): ListAction | null => {
  if (cause === "damaged") return { type: "startNew" };
  if (cause === "unwritable" && inFinder !== null) return { type: "showInFinder", path: inFinder };
  return null;
};

const whatNext = ({ cause, file }: StressListTrouble, again: boolean): string => {
  switch (cause) {
    case "damaged":
      return again
        ? `${START_NEW_LIST} keeps that file under a new name, deletes nothing, and begins an empty list, which fills again as lyric checks ask Claude.`
        : `Until that's put right, ${ASKS_AGAIN}.`;
    case "newer":
      return `Until you update SAW, ${ASKS_AGAIN}.`;
    case "unwritable":
      return again ? `SAW can't put that right itself. The list is at ${file}, and ${ASKS_AGAIN} meanwhile.` : `Until that's put right, ${ASKS_AGAIN}.`;
    case "no_folder":
      return `Until then, ${ASKS_AGAIN}.`;
  }
};

export const listNotice = (trouble: StressListTrouble, inARow: number): ListNotice => {
  const again = inARow >= CHECKS_IN_A_ROW_BEFORE_A_WAY_BACK;
  return {
    words: `${WHAT_THE_LIST_IS} ${whatIsWrong(trouble, again)} ${whatNext(trouble, again)}`,
    action: again ? wayBack(trouble) : null,
  };
};

export const noticeDue = (before: ListHealth, trouble: StressListTrouble): ListNotice | null => {
  const { inARow } = healthAfter(before, trouble);
  const firstOfItsCause = !before.said.includes(trouble.cause);
  return firstOfItsCause || inARow >= CHECKS_IN_A_ROW_BEFORE_A_WAY_BACK ? listNotice(trouble, inARow) : null;
};

export const actionLabel = (action: ListAction): string => (action.type === "startNew" ? START_NEW_LIST : SHOW_IN_FINDER);

export const newListStarted = (keptAs: string | null): string =>
  keptAs === null ? "SAW can read its list again, so nothing was changed." : `SAW started a new list. The damaged file is kept beside it as ${keptAs}.`;

export const newListNotStarted = (why: string): string => `A new list was not started: ${why}.`;
