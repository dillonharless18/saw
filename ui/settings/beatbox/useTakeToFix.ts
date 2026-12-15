import { useCallback, useEffect, useState } from "react";

import type { TakeView, TaughtView } from "../../bridge";
import { messageOf } from "../../errors";
import type { BeatboxBridge } from "./useTaughtSounds";

export function useTakeToFix(bridge: BeatboxBridge, onTake: boolean, showTaught: (taught: TaughtView) => void, tell: (told: string | null) => void) {
  const [take, setTake] = useState<TakeView | null>(null);

  useEffect(() => {
    if (!onTake) return;
    let shownNow = true;
    bridge.takeToFix().then(
      (now) => {
        if (shownNow) setTake(now);
      },
      (why: unknown) => tell(messageOf(why)),
    );
    return () => {
      shownNow = false;
    };
  }, [bridge, onTake, tell]);

  const teach = useCallback(
    (hit: number, pad: string) => {
      bridge.teachTakeHit(hit, pad).then(
        (now) => {
          setTake(now);
          if (now !== null) showTaught(now.taught);
          tell(null);
        },
        (why: unknown) => tell(messageOf(why)),
      );
    },
    [bridge, showTaught, tell],
  );

  const play = useCallback((hit: number) => bridge.playTakeHit(hit).catch((why: unknown) => tell(messageOf(why))), [bridge, tell]);

  return { take, teach, play };
}
