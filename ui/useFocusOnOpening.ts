import { useEffect, type RefObject } from "react";

export function useFocusOnOpening(opened: RefObject<HTMLElement | null>): void {
  useEffect(() => {
    opened.current?.focus();
  }, [opened]);
}
