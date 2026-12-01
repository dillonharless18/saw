import { useEffect, useState } from "react";

import type { Bridge, KeyboardName } from "./bridge";

type KeyboardsBridge = Pick<Bridge, "keyboards" | "onKeyboards">;

export function useOpenedKeyboards(bridge: KeyboardsBridge): KeyboardName[] | null {
  const [keyboards, setKeyboards] = useState<KeyboardName[] | null>(null);

  useEffect(() => {
    let aListWasPushed = false;
    const unsubscribe = bridge.onKeyboards((opened) => {
      aListWasPushed = true;
      setKeyboards(opened);
    });
    bridge
      .keyboards()
      .then((opened) => {
        if (!aListWasPushed) setKeyboards(opened);
      })
      .catch((error) => console.error("could not list the MIDI keyboards:", error));
    return unsubscribe;
  }, [bridge]);

  return keyboards;
}
