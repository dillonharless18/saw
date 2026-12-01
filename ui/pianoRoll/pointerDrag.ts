import { useEffect, useRef, useState } from "react";

export const DRAG_START_PX = 3;

export interface PointerDrag {
  onDrag(pointer: MouseEvent): void;
  onDrop(pointer: MouseEvent): void;
  onEnd(): void;
}

export type FollowPointer = (originX: number, drag: PointerDrag) => void;

export function usePointerDrag(dragUnderway: { current: boolean }): FollowPointer {
  const stopGesture = useRef<() => void>(() => {});
  useEffect(() => () => stopGesture.current(), []);

  return function follow(originX, drag) {
    stopGesture.current();
    let dragging = false;
    const draggingAt = (pointer: MouseEvent) => (dragging ||= Math.abs(pointer.clientX - originX) >= DRAG_START_PX);

    function onPointerMove(pointer: MouseEvent) {
      if (draggingAt(pointer)) drag.onDrag(pointer);
    }
    function onUp(pointer: MouseEvent) {
      if (pointer.button !== 0) return;
      const dropped = draggingAt(pointer);
      stopGesture.current();
      if (dropped) drag.onDrop(pointer);
    }
    function onKey(event: KeyboardEvent) {
      if (event.key !== "Escape") return;
      event.stopPropagation();
      stopGesture.current();
    }
    window.addEventListener("mousemove", onPointerMove);
    window.addEventListener("mouseup", onUp);
    window.addEventListener("keydown", onKey, true);
    dragUnderway.current = true;
    stopGesture.current = () => {
      window.removeEventListener("mousemove", onPointerMove);
      window.removeEventListener("mouseup", onUp);
      window.removeEventListener("keydown", onKey, true);
      dragUnderway.current = false;
      drag.onEnd();
      stopGesture.current = () => {};
    };
  };
}

export interface FollowedValue<T> {
  shown: T | null;
  follow(originX: number, valueAt: (pointer: MouseEvent) => T | null, onDrop: (value: T) => void): void;
}

export function useFollowedValue<T>(dragUnderway: { current: boolean }): FollowedValue<T> {
  const [shown, setShown] = useState<T | null>(null);
  const followPointer = usePointerDrag(dragUnderway);

  function follow(originX: number, valueAt: (pointer: MouseEvent) => T | null, onDrop: (value: T) => void) {
    followPointer(originX, {
      onDrag(pointer) {
        const value = valueAt(pointer);
        if (value !== null) setShown(value);
      },
      onDrop(pointer) {
        const value = valueAt(pointer);
        if (value !== null) onDrop(value);
      },
      onEnd: () => setShown(null),
    });
  }

  return { shown, follow };
}
