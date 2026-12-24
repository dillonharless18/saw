import { useEffect, useState } from "react";

import type { Unsubscribe } from "./bridge";
import { messageOf } from "./errors";

export interface KeptForSaw<B, T> {
  read(bridge: B): Promise<T>;
  listen(bridge: B, heard: (now: T) => void): Unsubscribe;
  couldNotRead: string;
}

export function useFailureInConsole(failed: string | null): void {
  useEffect(() => {
    if (failed !== null) console.error(failed);
  }, [failed]);
}

export function useKeptForSaw<B, T>(bridge: B, kept: KeptForSaw<B, T>): { value: T | null; failed: string | null } {
  const [value, setValue] = useState<T | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  useEffect(() => {
    let heard = false;
    const stop = kept.listen(bridge, (now) => {
      heard = true;
      setValue(now);
    });
    kept.read(bridge).then(
      (read) => {
        if (!heard) setValue(read);
      },
      (why: unknown) => setFailed(`${kept.couldNotRead}: ${messageOf(why)}`),
    );
    return stop;
  }, [bridge, kept]);
  return { value, failed };
}
