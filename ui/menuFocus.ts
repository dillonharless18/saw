import { useEffect, useRef } from "react";

export function useClosedByEscapeOrAPressOutside(menu: React.RefObject<HTMLElement | null>, onClose: () => void) {
  const latestClose = useRef(onClose);
  latestClose.current = onClose;
  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      if (event.key !== "Escape") return;
      event.stopPropagation();
      latestClose.current();
    }
    function onPress(event: MouseEvent) {
      if (event.target instanceof Node && menu.current?.contains(event.target)) return;
      latestClose.current();
    }
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("mousedown", onPress, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("mousedown", onPress, true);
    };
  }, [menu]);
}

export function useFirstItemFocused(menu: React.RefObject<HTMLElement | null>, showing: unknown) {
  useEffect(() => {
    menu.current?.querySelector<HTMLElement>("[role^=menuitem]:not([disabled])")?.focus();
  }, [menu, showing]);
}

export type MenuKey = "ArrowDown" | "ArrowUp" | "Home" | "End";

const isMenuKey = (key: string): key is MenuKey => key === "ArrowDown" || key === "ArrowUp" || key === "Home" || key === "End";

export function steppedItem(current: number, count: number, key: string): number | null {
  if (count === 0 || !isMenuKey(key)) return null;
  switch (key) {
    case "ArrowDown":
      return (current + 1) % count;
    case "ArrowUp":
      return current < 0 ? count - 1 : (current - 1 + count) % count;
    case "Home":
      return 0;
    case "End":
      return count - 1;
  }
}

const enabledItems = (menu: HTMLElement) =>
  [...menu.querySelectorAll<HTMLElement>("[role^=menuitem]")].filter((item) => !item.hasAttribute("disabled"));

export function movesBetweenItems(event: React.KeyboardEvent<HTMLElement>) {
  const items = enabledItems(event.currentTarget);
  const next = steppedItem(items.indexOf(document.activeElement as HTMLElement), items.length, event.key);
  if (next === null) return;
  event.preventDefault();
  event.stopPropagation();
  items[next].focus();
}
