import { useCallback, useEffect, useRef, useState, type Dispatch, type SetStateAction } from "react";

import type { Bridge, ExportFinished, ExportProgress } from "./bridge";

export const STILL_EXPORTING_AFTER_MS = 15_000;

const progressWords = (progress: ExportProgress, longWhile: boolean): string => (longWhile ? progress.still : progress.now);

export const exportWordsMayReplace = (now: string | null, ours: string | null, startedSinceOurs: boolean): boolean => startedSinceOurs || now === ours;

type SetNotice = Dispatch<SetStateAction<string | null>>;

export function useExportNotice(bridge: Bridge, setNotice: SetNotice) {
  const [finished, setFinished] = useState<ExportFinished | null>(null);
  const news = useRef(0);
  const ourWords = useRef<string | null>(null);
  const startedSinceShown = useRef(false);
  const progress = useRef<ExportProgress | null>(null);
  const longWhile = useRef(false);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);

  const stopTiming = useCallback(() => {
    if (timer.current !== null) clearTimeout(timer.current);
    timer.current = null;
    longWhile.current = false;
  }, []);

  const showInPlaceOfOurs = useCallback(
    (words: string) => {
      const ours = ourWords.current;
      const anyNotice = startedSinceShown.current;
      ourWords.current = words;
      startedSinceShown.current = false;
      setNotice((now) => (exportWordsMayReplace(now, ours, anyNotice) ? words : now));
    },
    [setNotice],
  );

  const showProgress = useCallback(() => {
    if (progress.current !== null) showInPlaceOfOurs(progressWords(progress.current, longWhile.current));
  }, [showInPlaceOfOurs]);

  const startTiming = useCallback(() => {
    if (timer.current !== null) return;
    timer.current = setTimeout(() => {
      longWhile.current = true;
      showProgress();
    }, STILL_EXPORTING_AFTER_MS);
  }, [showProgress]);

  useEffect(
    () =>
      bridge.onExportProgress((told) => {
        news.current += 1;
        progress.current = told;
        startTiming();
        showProgress();
      }),
    [bridge, startTiming, showProgress],
  );

  useEffect(
    () =>
      bridge.onExportFinished((ended) => {
        news.current += 1;
        stopTiming();
        progress.current = null;
        ourWords.current = null;
        startedSinceShown.current = false;
        setFinished(ended);
        setNotice(ended.words);
      }),
    [bridge, setNotice, stopTiming],
  );

  useEffect(() => stopTiming, [stopTiming]);

  const starting = useCallback(() => {
    startedSinceShown.current = true;
    return news.current;
  }, []);

  const replied = useCallback(
    (newsBefore: number, exporting: string | null) => {
      if (exporting === null) startedSinceShown.current = false;
      if (exporting === null || news.current !== newsBefore) return;
      showInPlaceOfOurs(exporting);
      startTiming();
    },
    [showInPlaceOfOurs, startTiming],
  );

  return { finished, starting, replied };
}
