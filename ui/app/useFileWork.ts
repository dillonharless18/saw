import { useCallback, useRef, type RefObject } from "react";

import { messageOf } from "../errors";
import { said, type Tell } from "../notice";

const FILE_WORK = "file work";

export interface FileWork {
  readonly projectWorkUnderWay: RefObject<boolean>;
  readonly withFile: (work: () => Promise<void>) => void;
  readonly claimingFileWork: <T>(whenBusy: () => Promise<T>, work: () => Promise<T>) => Promise<T>;
}

export function useFileWork(tell: Tell): FileWork {
  const projectWorkUnderWay = useRef(false);

  const withFile = useCallback((work: () => Promise<void>) => {
    if (projectWorkUnderWay.current) return;
    projectWorkUnderWay.current = true;
    work()
      .catch((error) => tell(said(FILE_WORK, messageOf(error))))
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
