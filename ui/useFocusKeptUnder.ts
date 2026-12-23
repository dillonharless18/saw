import { useEffect, useRef } from "react";

const nothingHasTheKeyboard = () => document.activeElement === null || document.activeElement === document.body;

export function useFocusKeptUnder(covered: boolean) {
  const lastFocused = useRef<EventTarget | null>(null);
  const coveredNow = useRef(covered);
  coveredNow.current = covered;

  useEffect(() => {
    const keep = (event: FocusEvent) => {
      if (!coveredNow.current) lastFocused.current = event.target;
    };
    document.addEventListener("focusin", keep);
    return () => document.removeEventListener("focusin", keep);
  }, []);

  useEffect(() => {
    const before = lastFocused.current;
    if (covered || !(before instanceof HTMLElement) || !before.isConnected || !nothingHasTheKeyboard()) return;
    before.focus();
  }, [covered]);
}
