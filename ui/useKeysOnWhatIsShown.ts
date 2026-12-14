import { useEffect, useLayoutEffect, useRef } from "react";

import type { Bridge } from "./bridge";
import type { KeyPress } from "./appKeys";
import { keyPressFromAPlugin, keyPressOf } from "./keyPress";

export type KeyTaken = (press: KeyPress) => boolean;

export function useKeysOnWhatIsShown(takenOnScreenNow: KeyTaken, bridge: Pick<Bridge, "onPluginKey">) {
  const takenNow = useRef(takenOnScreenNow);
  useLayoutEffect(() => {
    takenNow.current = takenOnScreenNow;
  });
  useLayoutEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (takenNow.current(keyPressOf(event))) event.preventDefault();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);
  useEffect(() => bridge.onPluginKey((key) => void takenNow.current(keyPressFromAPlugin(key))), [bridge]);
}
