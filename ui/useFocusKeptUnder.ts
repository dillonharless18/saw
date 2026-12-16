import { useEffect, useRef } from "react";

export function useFocusKeptUnder(covered: boolean) {
  const lastFocused = useRef<EventTarget | null>(null);

  useEffect(() => {
    const keep = (event: FocusEvent) => {
      lastFocused.current = event.target;
    };
    document.addEventListener("focusin", keep);
    return () => document.removeEventListener("focusin", keep);
  }, []);

  useEffect(() => {
    const before = lastFocused.current;
    if (covered || !(before instanceof HTMLElement) || !before.isConnected || document.activeElement === before) return;
    before.focus();
  }, [covered]);
}
