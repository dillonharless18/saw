import { useCallback, useEffect, useRef } from "react";

import type { Bridge, ExportFinished, ExportProgress } from "./bridge";
import { said, saidIfQuiet, saidInPlaceOfOwn, type NoticeEvent, type Tell } from "./notice";

export const STILL_EXPORTING_AFTER_MS = 15_000;

const progressWords = (progress: ExportProgress, longWhile: boolean): string => (longWhile ? progress.still : progress.now);

const EXPORTING = "exporting";
const EXPORT_FINISHED = "export finished";

export const exportWordsShown = (words: string, spokenBefore: boolean, startedSinceSpoken: boolean): NoticeEvent => {
  if (startedSinceSpoken) return said(EXPORTING, words);
  return spokenBefore ? saidInPlaceOfOwn(EXPORTING, words) : saidIfQuiet(EXPORTING, words);
};

export const finishedNotice = ({ words, inFinder }: ExportFinished): NoticeEvent =>
  inFinder === null ? said(EXPORT_FINISHED, words) : said(EXPORT_FINISHED, words, { type: "showInFinder", path: inFinder });

export function useExportNotice(bridge: Bridge, tell: Tell) {
  const news = useRef(0);
  const spoken = useRef(false);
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
      const event = exportWordsShown(words, spoken.current, startedSinceShown.current);
      spoken.current = true;
      startedSinceShown.current = false;
      tell(event);
    },
    [tell],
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
        spoken.current = false;
        startedSinceShown.current = false;
        tell(finishedNotice(ended));
      }),
    [bridge, tell, stopTiming],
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

  return { starting, replied };
}
