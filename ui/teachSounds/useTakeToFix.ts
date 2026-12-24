import { useCallback, useEffect, useState } from "react";

import type { Bridge, TakeView, TaughtView } from "../bridge";
import { messageOf } from "../errors";

export type TakeToFixBridge = Pick<Bridge, "takeToFix" | "teachTakeHit" | "playTakeHit">;

export interface TakeToFixShell {
  bridge: TakeToFixBridge;
  takeAsked: number | null;
  showTaught(taught: TaughtView): void;
  tell(told: string | null): void;
  onTaught(): void;
}

export function useTakeToFix({ bridge, takeAsked, showTaught, tell, onTaught }: TakeToFixShell) {
  const [take, setTake] = useState<TakeView | null>(null);

  useEffect(() => {
    if (takeAsked === null) {
      setTake(null);
      return;
    }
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
  }, [bridge, takeAsked, tell]);

  const teach = useCallback(
    (hit: number, pad: string) => {
      bridge.teachTakeHit(hit, pad).then(
        (now) => {
          setTake(now);
          tell(null);
          if (now === null) return;
          showTaught(now.taught);
          onTaught();
        },
        (why: unknown) => tell(messageOf(why)),
      );
    },
    [bridge, showTaught, tell, onTaught],
  );

  const play = useCallback((hit: number) => bridge.playTakeHit(hit).catch((why: unknown) => tell(messageOf(why))), [bridge, tell]);

  return { take, teach, play };
}
