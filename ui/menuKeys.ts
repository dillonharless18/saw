import type { KeyboardEvent } from "react";

import type { MenuAt } from "./useKeptOnScreen";

export const MENU_KEYS = "Shift+F10 ContextMenu";

export const asksForMenu = (event: KeyboardEvent) =>
  event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey && !event.metaKey && !event.ctrlKey && !event.altKey);

const menuUnder = (element: Element | null): MenuAt => {
  const { left, bottom } = element?.getBoundingClientRect() ?? { left: 0, bottom: 0 };
  return { x: left, y: bottom };
};

export const menuAskedFromKeys = (event: KeyboardEvent, under: () => Element | null): MenuAt | null => {
  if (!asksForMenu(event)) return null;
  event.preventDefault();
  event.stopPropagation();
  return menuUnder(under());
};
