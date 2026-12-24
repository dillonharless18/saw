import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";

import { edgesClass, edgesHidden, NOTHING_HIDDEN, sameEdges, type EdgesHidden, type ScrollAxis, type ScrollSpan } from "./edgesHidden";

export interface ScrollEdgesProps {
  axis: ScrollAxis;
  className: string;
  label: string;
  children: ReactNode;
}

function spanOf(element: HTMLElement, axis: ScrollAxis): ScrollSpan {
  return axis === "x"
    ? { start: element.scrollLeft, size: element.clientWidth, whole: element.scrollWidth }
    : { start: element.scrollTop, size: element.clientHeight, whole: element.scrollHeight };
}

function useEdgesHidden(axis: ScrollAxis) {
  const view = useRef<HTMLDivElement>(null);
  const [hidden, setHidden] = useState<EdgesHidden>(NOTHING_HIDDEN);
  const measure = useCallback(() => {
    const element = view.current;
    if (!element) return;
    const now = edgesHidden(spanOf(element, axis));
    setHidden((was) => (sameEdges(was, now) ? was : now));
  }, [axis]);

  useLayoutEffect(function measureAfterEachRender() {
    measure();
  });

  useEffect(
    function measureOnScrollAndResize() {
      const element = view.current;
      if (!element) return;
      element.addEventListener("scroll", measure);
      const resized = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(measure);
      resized?.observe(element);
      return () => {
        element.removeEventListener("scroll", measure);
        resized?.disconnect();
      };
    },
    [measure],
  );

  return { view, hidden };
}

export function ScrollEdges({ axis, className, label, children }: ScrollEdgesProps) {
  const { view, hidden } = useEdgesHidden(axis);
  return (
    <div className={edgesClass(`scroll-edges is-${axis} ${className}`, hidden)}>
      <div className="scroll-edges-view" role="group" aria-label={label} ref={view}>
        {children}
      </div>
    </div>
  );
}
