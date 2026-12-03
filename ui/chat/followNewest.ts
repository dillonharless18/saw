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

export function afterScroll(now: Following, geometry: ScrollGeometry, previousTop: number): Following {
  if (atTheBottom(geometry)) return FOLLOWING;
  if (geometry.scrollTop < previousTop) return { following: false, newBelow: now.newBelow };
  return now;
}

export function afterNewContent(now: Following): Following {
  if (now.following || now.newBelow) return now;
  return { following: false, newBelow: true };
}

export function useFollowNewest(listRef: RefObject<HTMLElement | null>, changes: DependencyList) {
  const [now, setNow] = useState(FOLLOWING);
  const latest = useRef(now);
  const lastTop = useRef(0);
  const scrollToTheEnd = useCallback(() => {
    const list = listRef.current;
    if (!list) return;
    list.scrollTop = list.scrollHeight;
    lastTop.current = list.scrollTop;
  }, [listRef]);
  const move = useCallback((next: Following) => {
    latest.current = next;
    setNow(next);
  }, []);

  useEffect(
    function noticeScrolling() {
      const list = listRef.current;
      if (!list) return;
      const onScroll = () => {
        move(afterScroll(latest.current, list, lastTop.current));
        lastTop.current = list.scrollTop;
      };
      list.addEventListener("scroll", onScroll);
      return () => list.removeEventListener("scroll", onScroll);
    },
    [listRef, move],
  );

  useEffect(function keepTheNewestMessageInView() {
    const next = afterNewContent(latest.current);
    if (next.following) scrollToTheEnd();
    else if (next !== latest.current) move(next);
  }, changes);

  const jumpToNewest = useCallback(() => {
    move(FOLLOWING);
    scrollToTheEnd();
  }, [move, scrollToTheEnd]);

  return { newBelow: now.newBelow, jumpToNewest };
}
