import { useCallback, useRef } from "react";

import type { Bridge } from "../bridge";
import { messageOf } from "../errors";
import { atRest, healthAfter, isTrouble, newListNotStarted, newListStarted, NO_TROUBLE_YET, noticeDue, type ListAction, type ListSeen } from "../model/wordStress/listHealth";
import { cleared, emptied, said, type Tell } from "../notice";

const LIST_TROUBLE = "word stress list trouble";
const NEW_LIST = "new word stress list";
const LIST_IN_FINDER = "word stress list in finder";

export interface StressListShell {
  readonly bridge: Pick<Bridge, "startNewWordStressList" | "showInFinder">;
  readonly tell: Tell;
}

export function useStressList({ bridge, tell }: StressListShell) {
  const health = useRef(NO_TROUBLE_YET);

  const checked = useCallback(
    (seen: ListSeen) => {
      const before = health.current;
      health.current = healthAfter(before, seen);
      const due = isTrouble(seen) ? noticeDue(before, seen) : null;
      if (due !== null) tell(due.action === null ? said(LIST_TROUBLE, due.words) : said(LIST_TROUBLE, due.words, { type: "wordStressList", action: due.action }));
      else if (health.current.failing === null) tell(cleared(LIST_TROUBLE));
    },
    [tell],
  );

  const act = useCallback(
    (action: ListAction) => {
      if (action.type === "showInFinder") {
        bridge.showInFinder(action.path).catch((error: unknown) => tell(said(LIST_IN_FINDER, messageOf(error))));
        return;
      }
      tell(emptied);
      bridge.startNewWordStressList().then(
        (keptAs) => {
          health.current = atRest(health.current);
          tell(said(NEW_LIST, newListStarted(keptAs)));
        },
        (error: unknown) => tell(said(NEW_LIST, newListNotStarted(messageOf(error)))),
      );
    },
    [bridge, tell],
  );

  return { checked, act };
}
