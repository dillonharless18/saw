import { useCallback, useEffect, useRef, useState, type DependencyList, type RefObject } from "react";

export interface ScrollGeometry {
  scrollTop: number;
  scrollHeight: number;
  clientHeight: number;
}

export interface Following {
  following: boolean;
  newBelow: boolean;
}

export const FOLLOWING: Following = { following: true, newBelow: false };
const NEAR_ENOUGH_PX = 24;

export function atTheBottom({ scrollTop, scrollHeight, clientHeight }: ScrollGeometry): boolean {
  return scrollHeight - clientHeight - scrollTop <= NEAR_ENOUGH_PX;
}

export function afterScroll(now: Following, geometry: ScrollGeometry): Following {
  if (atTheBottom(geometry)) return FOLLOWING;
  return { following: false, newBelow: now.newBelow };
}

export function afterNewContent(now: Following): Following {
  if (now.following || now.newBelow) return now;
  return { following: false, newBelow: true };
}

function scrollToTheEnd(list: HTMLElement | null) {
  if (list) list.scrollTop = list.scrollHeight;
}

export function useFollowNewest(listRef: RefObject<HTMLElement | null>, changes: DependencyList) {
  const [now, setNow] = useState(FOLLOWING);
  const latest = useRef(now);
  const move = useCallback((next: Following) => {
    latest.current = next;
    setNow(next);
  }, []);

  useEffect(
    function noticeScrolling() {
      const list = listRef.current;
      if (!list) return;
      const onScroll = () => move(afterScroll(latest.current, list));
      list.addEventListener("scroll", onScroll);
      return () => list.removeEventListener("scroll", onScroll);
    },
    [listRef, move],
  );

  useEffect(function keepTheNewestMessageInView() {
    const next = afterNewContent(latest.current);
    if (next.following) scrollToTheEnd(listRef.current);
    else if (next !== latest.current) move(next);
  }, changes);

  const jumpToNewest = useCallback(() => {
    move(FOLLOWING);
    scrollToTheEnd(listRef.current);
  }, [listRef, move]);

  return { newBelow: now.newBelow, jumpToNewest };
}
