import { useEffect, useLayoutEffect, useRef, type KeyboardEvent, type MouseEvent } from "react";

import { DEFAULT_PANE_SIZES, PANE_LIMITS, PANE_NAMES, axisOf, edgeOf, sizeAfterDrag, sizeAfterKey, type Axis, type Pane } from "./paneSizes";

export interface PaneDividerProps {
  pane: Pane;
  size: number;
  onDragging: (size: number | null) => void;
  onResize: (size: number) => void;
}

interface Drag {
  startAt: number;
  startSize: number;
  size: number;
}

const MAIN_BUTTON = 0;

const paneBeside = (pane: Pane, divider: Element) => (edgeOf(pane).paneComesFirst ? divider.previousElementSibling : divider.nextElementSibling);

interface Along {
  dimension: "width" | "height";
  pointer: "clientX" | "clientY";
  orientation: "vertical" | "horizontal";
  resizing: string;
  startsFrom: "drawn" | "kept";
}

const ALONG: Record<Axis, Along> = {
  across: { dimension: "width", pointer: "clientX", orientation: "vertical", resizing: "resizing-a-pane", startsFrom: "drawn" },
  down: { dimension: "height", pointer: "clientY", orientation: "horizontal", resizing: "resizing-a-pane-down", startsFrom: "kept" },
};

const pointerAlong = (pane: Pane, event: { clientX: number; clientY: number }) => event[ALONG[axisOf(pane)].pointer];

function sizeToStartFrom(pane: Pane, divider: Element, kept: number): number {
  const along = ALONG[axisOf(pane)];
  if (along.startsFrom === "kept") return kept;
  const drawn = paneBeside(pane, divider)?.getBoundingClientRect()[along.dimension] ?? 0;
  return drawn > 0 ? Math.min(kept, Math.round(drawn)) : kept;
}

export function PaneDivider({ pane, size, onDragging, onResize }: PaneDividerProps) {
  const along = ALONG[axisOf(pane)];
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
    const startSize = sizeToStartFrom(pane, event.currentTarget, size);
    drag.current = { startAt: pointerAlong(pane, event), startSize, size: startSize };
    const move = (moved: globalThis.MouseEvent) => {
      if (drag.current === null) return;
      const next = sizeAfterDrag(pane, drag.current.startSize, pointerAlong(pane, moved) - drag.current.startAt);
      if (next === drag.current.size) return;
      drag.current = { ...drag.current, size: next };
      latest.current.onDragging(next);
    };
    const end = () => {
      stopDrag.current();
      const ended = drag.current;
      drag.current = null;
      if (ended !== null) latest.current.onResize(ended.size);
    };
    stopDrag.current = () => {
      window.removeEventListener("mousemove", move);
      window.removeEventListener("mouseup", end);
      document.body.classList.remove(along.resizing);
    };
    window.addEventListener("mousemove", move);
    window.addEventListener("mouseup", end);
    document.body.classList.add(along.resizing);
  };

  const moveByKey = (event: KeyboardEvent) => {
    const next = sizeAfterKey(pane, size, event.key);
    if (next === null) return;
    event.preventDefault();
    onResize(next);
  };

  const reset = () => onResize(DEFAULT_PANE_SIZES[pane]);

  const { least, most } = PANE_LIMITS[pane];
  return (
    <div
      role="separator"
      aria-orientation={along.orientation}
      aria-label={`Resize ${PANE_NAMES[pane]}`}
      aria-valuenow={size}
      aria-valuemin={least}
      aria-valuemax={most}
      tabIndex={0}
      title={`Drag to resize the ${PANE_NAMES[pane]}; double-click for its default ${along.dimension}`}
      className="pane-divider"
      onMouseDown={startDrag}
      onDoubleClick={reset}
      onKeyDown={moveByKey}
    />
  );
}
