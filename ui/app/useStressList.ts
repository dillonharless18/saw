import { useCallback, useRef, useState } from "react";

import type { Bridge } from "../bridge";
import { messageOf } from "../errors";
import { atRest, healthAfter, isTrouble, newListNotStarted, newListStarted, NO_TROUBLE_YET, noticeDue, type ListAction, type ListNotice, type ListSeen } from "../model/wordStress/listHealth";
import { useLatest } from "../useLatest";
import type { SetNotice } from "./setNotice";

export interface StressListShell {
  readonly bridge: Pick<Bridge, "startNewWordStressList" | "showInFinder">;
  readonly notice: string | null;
  readonly setNotice: SetNotice;
}

export function useStressList({ bridge, notice, setNotice }: StressListShell) {
  const health = useRef(NO_TROUBLE_YET);
  const [shown, setShown] = useState<ListNotice | null>(null);
  const shownNow = useLatest(shown);

  const checked = useCallback(
    (seen: ListSeen) => {
      const before = health.current;
      health.current = healthAfter(before, seen);
      const due = isTrouble(seen) ? noticeDue(before, seen) : null;
      if (due !== null) {
        setShown(due);
        setNotice(due.words);
      } else if (health.current.failing === null) {
        const ours = shownNow.current?.words;
        setNotice((now) => (now === ours ? null : now));
      }
    },
    [shownNow, setNotice],
  );

  const act = useCallback(
    (action: ListAction) => {
      if (action.type === "showInFinder") {
        bridge.showInFinder(action.path).catch((error: unknown) => setNotice(messageOf(error)));
        return;
      }
      setNotice(null);
      bridge.startNewWordStressList().then(
        (keptAs) => {
          health.current = atRest(health.current);
          setNotice(newListStarted(keptAs));
        },
        (error: unknown) => setNotice(newListNotStarted(messageOf(error))),
      );
    },
    [bridge, setNotice],
  );

  const action = shown !== null && shown.words === notice ? shown.action : null;
  return { checked, action, act };
}
