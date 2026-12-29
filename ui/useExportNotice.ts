import { useCallback, useEffect, useRef } from "react";

import type { Bridge } from "./bridge";
import { EXPORT_AT_REST, exportStep, STILL_EXPORTING_AFTER_MS, type ExportEvent } from "./exportNotice";
import type { Tell } from "./notice";

export function useExportNotice(bridge: Bridge, tell: Tell) {
  const state = useRef(EXPORT_AT_REST);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);

  const stopTimer = useCallback(() => {
    if (timer.current !== null) clearTimeout(timer.current);
    timer.current = null;
  }, []);

  const run = useCallback(
    (event: ExportEvent) => {
      const { next, action } = exportStep(state.current, event);
      state.current = next;
      if (action.timer === "start") timer.current = setTimeout(() => run({ kind: "longWhile" }), STILL_EXPORTING_AFTER_MS);
      if (action.timer === "stop") stopTimer();
      if (action.tell) tell(action.tell);
    },
    [tell, stopTimer],
  );

  useEffect(() => bridge.onExportProgress((told) => run({ kind: "progress", told })), [bridge, run]);
  useEffect(() => bridge.onExportFinished((ended) => run({ kind: "finished", ended })), [bridge, run]);
  useEffect(() => stopTimer, [stopTimer]);

  const starting = useCallback(() => {
    run({ kind: "started" });
    return state.current.news;
  }, [run]);

  const replied = useCallback((newsBefore: number, exporting: string | null) => run({ kind: "replied", newsBefore, exporting }), [run]);

  return { starting, replied };
}
