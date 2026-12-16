import { useCallback, useEffect, useMemo, useReducer, useRef } from "react";

import type { Bridge } from "./bridge";
import { AT_LAUNCH, openingAfter, openingScreen } from "./openingState";

export const STILL_OPENING_AFTER_MS = 10_000;

export function useOpeningScreen(bridge: Bridge) {
  const [state, dispatch] = useReducer(openingAfter, AT_LAUNCH);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);

  const stopTiming = useCallback(() => {
    if (timer.current !== null) clearTimeout(timer.current);
    timer.current = null;
  }, []);

  useEffect(
    () =>
      bridge.onProjectOpening((opening) => {
        stopTiming();
        dispatch({ type: "told", opening });
        timer.current = setTimeout(() => dispatch({ type: "aWhile" }), STILL_OPENING_AFTER_MS);
      }),
    [bridge, stopTiming],
  );

  useEffect(() => stopTiming, [stopTiming]);

  const began = useCallback(() => dispatch({ type: "began" }), []);

  const ended = useCallback(() => {
    stopTiming();
    dispatch({ type: "ended" });
  }, [stopTiming]);

  const screen = useMemo(() => openingScreen(state), [state]);
  return { screen, began, ended };
}
