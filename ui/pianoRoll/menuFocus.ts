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
    menu.current?.querySelector<HTMLElement>("[role=menuitem]:not([disabled])")?.focus();
  }, [menu, showing]);
}
