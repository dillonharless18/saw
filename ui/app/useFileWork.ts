import { useCallback, useRef } from "react";

import { messageOf } from "../errors";
import type { SetNotice } from "./appShell";

export function useFileWork(setNotice: SetNotice) {
  const projectWorkUnderWay = useRef(false);

  const withFile = useCallback((work: () => Promise<void>) => {
    if (projectWorkUnderWay.current) return;
    projectWorkUnderWay.current = true;
    work()
      .catch((error) => setNotice(messageOf(error)))
      .finally(() => {
        projectWorkUnderWay.current = false;
      });
  }, []);

  const claimingFileWork = useCallback(async <T,>(whenBusy: () => Promise<T>, work: () => Promise<T>): Promise<T> => {
    if (projectWorkUnderWay.current) return whenBusy();
    projectWorkUnderWay.current = true;
    try {
      return await work();
    } finally {
      projectWorkUnderWay.current = false;
    }
  }, []);

  return { projectWorkUnderWay, withFile, claimingFileWork };
}
