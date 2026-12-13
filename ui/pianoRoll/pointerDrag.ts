import { useEffect, useRef, useState } from "react";

export const DRAG_START_PX = 3;

export interface PointerDrag {
  onDrag(pointer: MouseEvent): void;
  onDrop(pointer: MouseEvent): void;
  onStill?(pointer: MouseEvent): void;
  onEnd(): void;
}

export type FarEnoughToDrag = (pointer: MouseEvent) => boolean;

export const sidewaysFrom = (originX: number): FarEnoughToDrag => (pointer) => Math.abs(pointer.clientX - originX) >= DRAG_START_PX;

export const anyWayFrom = (originX: number, originY: number): FarEnoughToDrag => (pointer) =>
  Math.hypot(pointer.clientX - originX, pointer.clientY - originY) >= DRAG_START_PX;

export type FollowPointer = (farEnough: FarEnoughToDrag, drag: PointerDrag) => void;

export function usePointerDrag(dragUnderway: { current: boolean } = { current: false }): FollowPointer {
  const stopGesture = useRef<() => void>(() => {});
  useEffect(() => () => stopGesture.current(), []);

  return function follow(farEnough, drag) {
    stopGesture.current();
    let dragging = false;
    const draggingAt = (pointer: MouseEvent) => (dragging ||= farEnough(pointer));

    function onPointerMove(pointer: MouseEvent) {
      if (draggingAt(pointer)) drag.onDrag(pointer);
    }
    function onUp(pointer: MouseEvent) {
      if (pointer.button !== 0) return;
      const dropped = draggingAt(pointer);
      stopGesture.current();
      if (dropped) drag.onDrop(pointer);
      else drag.onStill?.(pointer);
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
    followPointer(sidewaysFrom(originX), {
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
