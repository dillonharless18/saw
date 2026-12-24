import { useLayoutEffect, useRef } from "react";

import { scrollTopShowingARowThatGainedAHit } from "./rowInView";

export function useRowsInView<Scroller extends HTMLElement>(rows: readonly string[], rowsWithHits: readonly string[]) {
  const scroller = useRef<Scroller>(null);
  const hadHits = useRef<readonly string[]>([]);
  useLayoutEffect(() => {
    if (scroller.current) scroller.current.scrollTop = scroller.current.scrollHeight;
  }, []);
  useLayoutEffect(() => {
    if (scroller.current) scroller.current.scrollTop = scrollTopShowingARowThatGainedAHit(rows, hadHits.current, rowsWithHits, scroller.current);
    hadHits.current = rowsWithHits;
  });
  return scroller;
}
