import { useCallback, useEffect, useState } from "react";

import type { Unsubscribe } from "../bridge";
import { messageOf } from "../errors";

export interface KeptSwitch {
  read(): Promise<boolean>;
  write(on: boolean): Promise<void>;
  heard?(callback: (on: boolean) => void): Unsubscribe;
}

export function useKeptSwitch(kept: KeptSwitch) {
  const [on, setOn] = useState<boolean | null>(null);
  const [failed, setFailed] = useState<string | null>(null);

  useEffect(() => {
    let heard = false;
    const stop = kept.heard?.((now) => {
      heard = true;
      setOn(now);
    });
    kept.read().then(
      (read) => {
        if (!heard) setOn(read);
      },
      (why: unknown) => setFailed(messageOf(why)),
    );
    return stop;
  }, [kept]);

  const set = useCallback(
    (now: boolean) =>
      kept.write(now).then(
        () => {
          setFailed(null);
          setOn(now);
        },
        (why: unknown) => setFailed(messageOf(why)),
      ),
    [kept],
  );

  return { on, failed, set };
}
