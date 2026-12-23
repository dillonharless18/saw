import { useCallback, useRef, useState } from "react";

import type { Bridge, StressListTrouble } from "../bridge";
import { messageOf } from "../errors";
import { healthAfter, newListNotStarted, newListStarted, NO_TROUBLE_YET, noticeDue, type ListAction, type ListNotice } from "../model/wordStress/listHealth";
import { useLatest } from "../useLatest";
import type { SetNotice } from "./setNotice";

export interface StressListShell {
  readonly bridge: Pick<Bridge, "startNewWordStressList" | "showInFinder">;
  readonly notice: string | null;
  readonly setNotice: SetNotice;
}

export function useStressList({ bridge, notice, setNotice }: StressListShell) {
  const health = useRef(NO_TROUBLE_YET);
  const [said, setSaid] = useState<ListNotice | null>(null);
  const saidLast = useLatest(said);

  const checked = useCallback(
    (trouble: StressListTrouble | null) => {
      const due = trouble === null ? null : noticeDue(health.current, trouble);
      health.current = healthAfter(health.current, trouble);
      if (due !== null) {
        setSaid(due);
        setNotice(due.words);
      } else if (trouble === null) {
        const ours = saidLast.current?.words;
        setNotice((now) => (now === ours ? null : now));
      }
    },
    [saidLast, setNotice],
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
          health.current = healthAfter(health.current, null);
          setNotice(newListStarted(keptAs));
        },
        (error: unknown) => setNotice(newListNotStarted(messageOf(error))),
      );
    },
    [bridge, setNotice],
  );

  const action = said !== null && said.words === notice ? said.action : null;
  return { checked, action, act };
}
