import { useEffect, useLayoutEffect, useRef } from "react";

import type { Bridge } from "./bridge";
import type { KeyPress } from "./appKeys";
import { keyPressFromAPlugin, keyPressOf } from "./keyPress";

type KeyTaken = (press: KeyPress, inThisWindow: boolean) => boolean;

export function useKeysOnWhatIsShown(takenOnScreenNow: KeyTaken, bridge: Pick<Bridge, "onPluginKey">) {
  const takenNow = useRef(takenOnScreenNow);
  useLayoutEffect(() => {
    takenNow.current = takenOnScreenNow;
  });
  useLayoutEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (takenNow.current(keyPressOf(event), true)) event.preventDefault();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);
  useEffect(() => bridge.onPluginKey((key) => void takenNow.current(keyPressFromAPlugin(key), false)), [bridge]);
}
