import { useCallback, useEffect, useRef, type Dispatch, type SetStateAction } from "react";

import { openingWords } from "./appView";
import type { Bridge, ProjectOpening } from "./bridge";

export const STILL_OPENING_AFTER_MS = 10_000;

type SetNotice = Dispatch<SetStateAction<string | null>>;

export function useOpeningNotice(bridge: Bridge, setNotice: SetNotice) {
  const underWay = useRef(false);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);

  const stopTiming = useCallback(() => {
    if (timer.current !== null) clearTimeout(timer.current);
    timer.current = null;
  }, []);

  const show = useCallback(
    (opening: ProjectOpening) => {
      stopTiming();
      setNotice(openingWords(opening, false));
      timer.current = setTimeout(() => setNotice(openingWords(opening, true)), STILL_OPENING_AFTER_MS);
    },
    [setNotice, stopTiming],
  );

  useEffect(
    () =>
      bridge.onProjectOpening((opening) => {
        if (underWay.current) show(opening);
      }),
    [bridge, show],
  );

  useEffect(() => stopTiming, [stopTiming]);

  const began = useCallback(() => {
    underWay.current = true;
  }, []);

  const ended = useCallback(() => {
    underWay.current = false;
    stopTiming();
  }, [stopTiming]);

  return { began, ended };
}
