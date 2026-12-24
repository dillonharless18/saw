import { useEffect, useRef, useState, type MouseEvent as ReactMouseEvent, type RefObject } from "react";

import { useFocusOnOpening } from "./useFocusOnOpening";
import { placedWithin, type Place } from "./windowPlace";

export interface MovedWindow {
  place: Place;
  own: RefObject<HTMLElement | null>;
  startMoving(event: ReactMouseEvent): void;
}

export function useMovedWindow(firstPlace: Place): MovedWindow {
  const [place, setPlace] = useState(firstPlace);
  const own = useRef<HTMLElement>(null);
  const stopMoving = useRef<(() => void) | null>(null);
  useEffect(() => () => stopMoving.current?.(), []);
  useFocusOnOpening(own);

  const startMoving = (event: ReactMouseEvent) => {
    if (event.button !== 0 || (event.target as HTMLElement).closest("button")) return;
    event.preventDefault();
    const from = { x: event.clientX, y: event.clientY, place };
    const size = own.current?.getBoundingClientRect() ?? { width: 0, height: 0 };
    const onMove = (move: MouseEvent) =>
      setPlace(
        placedWithin(
          { left: from.place.left + move.clientX - from.x, top: from.place.top + move.clientY - from.y },
          size,
          { width: window.innerWidth, height: window.innerHeight },
        ),
      );
    const stop = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", stop);
      stopMoving.current = null;
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", stop);
    stopMoving.current = stop;
  };

  return { place, own, startMoving };
}
