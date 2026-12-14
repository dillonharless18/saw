import { useLayoutEffect, useState } from "react";

import { placedWithin, type Place } from "./windowPlace";

export interface MenuAt {
  x: number;
  y: number;
}

export function useKeptOnScreen(menu: React.RefObject<HTMLElement | null>, at: MenuAt): Place {
  const [place, setPlace] = useState<Place>({ left: at.x, top: at.y });
  useLayoutEffect(() => {
    const size = menu.current?.getBoundingClientRect() ?? { width: 0, height: 0 };
    setPlace(placedWithin({ left: at.x, top: at.y }, size, { width: window.innerWidth, height: window.innerHeight }));
  }, [menu, at]);
  return place;
}
