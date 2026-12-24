import { useLayoutEffect, useRef } from "react";

export function useOpenedAtTheFoot<Scroller extends HTMLElement>() {
  const scroller = useRef<Scroller>(null);
  useLayoutEffect(() => {
    if (scroller.current) scroller.current.scrollTop = scroller.current.scrollHeight;
  }, []);
  return scroller;
}
