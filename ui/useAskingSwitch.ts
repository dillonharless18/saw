import { useCallback, useEffect, useRef } from "react";

import type { Bridge } from "./bridge";

type AskingBridge = Pick<Bridge, "askingBeforeDiscarding" | "setAskingBeforeDiscarding" | "onAskingBeforeDiscarding">;

export function useAskingSwitch(bridge: AskingBridge) {
  const asking = useRef(true);
  const settledSinceTheFirstRead = useRef(false);
  const settle = useCallback((on: boolean) => {
    settledSinceTheFirstRead.current = true;
    asking.current = on;
  }, []);

  useEffect(() => {
    settledSinceTheFirstRead.current = false;
    const unsubscribe = bridge.onAskingBeforeDiscarding(settle);
    bridge
      .askingBeforeDiscarding()
      .then((on) => {
        if (!settledSinceTheFirstRead.current) asking.current = on;
      })
      .catch((error) => console.error("could not read whether to ask before discarding a proposal:", error));
    return unsubscribe;
  }, [bridge, settle]);

  const askingIsOn = useCallback(() => asking.current, []);
  const stopAsking = useCallback(() => {
    settle(false);
    bridge
      .setAskingBeforeDiscarding(false)
      .catch((error) => console.error("could not turn off asking before discarding a proposal:", error));
  }, [bridge, settle]);

  return { askingIsOn, stopAsking };
}
