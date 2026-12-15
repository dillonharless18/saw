import { useEffect, useLayoutEffect, useRef, type KeyboardEvent, type MouseEvent } from "react";

import { DEFAULT_PANE_WIDTHS, PANE_LIMITS, PANE_NAMES, edgeOf, widthAfterDrag, widthAfterKey, type Pane } from "./paneWidths";

export interface PaneDividerProps {
  pane: Pane;
  width: number;
  onDragging: (width: number | null) => void;
  onResize: (width: number) => void;
}

interface Drag {
  startX: number;
  startWidth: number;
  width: number;
}

const MAIN_BUTTON = 0;

const paneBeside = (pane: Pane, divider: Element) => (edgeOf(pane) === "right" ? divider.previousElementSibling : divider.nextElementSibling);

function widthAsDrawn(pane: Pane, divider: Element, kept: number): number {
  const drawn = paneBeside(pane, divider)?.getBoundingClientRect().width ?? 0;
  return drawn > 0 ? Math.min(kept, Math.round(drawn)) : kept;
}

export function PaneDivider({ pane, width, onDragging, onResize }: PaneDividerProps) {
  const drag = useRef<Drag | null>(null);
  const stopDrag = useRef<() => void>(() => undefined);
  const latest = useRef({ onDragging, onResize });
  useLayoutEffect(() => {
    latest.current = { onDragging, onResize };
  });
  useEffect(
    () => () => {
      stopDrag.current();
      if (drag.current !== null) latest.current.onDragging(null);
      drag.current = null;
    },
    [],
  );

  const startDrag = (event: MouseEvent) => {
    if (event.button !== MAIN_BUTTON) return;
    event.preventDefault();
    const startWidth = widthAsDrawn(pane, event.currentTarget, width);
    drag.current = { startX: event.clientX, startWidth, width: startWidth };
    const move = (moved: globalThis.MouseEvent) => {
      if (drag.current === null) return;
      const next = widthAfterDrag(pane, drag.current.startWidth, moved.clientX - drag.current.startX);
      if (next === drag.current.width) return;
      drag.current = { ...drag.current, width: next };
      latest.current.onDragging(next);
    };
    const end = () => {
      stopDrag.current();
      const ended = drag.current;
      drag.current = null;
      if (ended !== null) latest.current.onResize(ended.width);
    };
    stopDrag.current = () => {
      window.removeEventListener("mousemove", move);
      window.removeEventListener("mouseup", end);
      document.body.classList.remove("resizing-a-pane");
    };
    window.addEventListener("mousemove", move);
    window.addEventListener("mouseup", end);
    document.body.classList.add("resizing-a-pane");
  };

  const moveByKey = (event: KeyboardEvent) => {
    const next = widthAfterKey(pane, width, event.key);
    if (next === null) return;
    event.preventDefault();
    onResize(next);
  };

  const reset = () => onResize(DEFAULT_PANE_WIDTHS[pane]);

  const { least, most } = PANE_LIMITS[pane];
  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={`Resize ${PANE_NAMES[pane]}`}
      aria-valuenow={width}
      aria-valuemin={least}
      aria-valuemax={most}
      tabIndex={0}
      title={`Drag to resize the ${PANE_NAMES[pane]}; double-click for its default width`}
      className="pane-divider"
      onMouseDown={startDrag}
      onDoubleClick={reset}
      onKeyDown={moveByKey}
    />
  );
}
