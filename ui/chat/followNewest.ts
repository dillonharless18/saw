import { useEffect, type DependencyList, type RefObject } from "react";

export function useFollowNewest(listRef: RefObject<HTMLElement | null>, changes: DependencyList) {
  useEffect(function keepTheNewestMessageInView() {
    const list = listRef.current;
    if (list) list.scrollTop = list.scrollHeight;
  }, changes);
}
