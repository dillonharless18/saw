import { useEffect, useRef, useState } from "react";

import { closingOnEscape } from "./keyPress";

const isPointerClick = (event: React.MouseEvent) => event.detail > 0;

export const clickGivingKeysBack = (action: () => void) => (event: React.MouseEvent<HTMLButtonElement>) => {
  if (isPointerClick(event)) event.currentTarget.blur();
  action();
};

export const choiceGivingKeysBack = (action: (chosen: string) => void) => (event: React.ChangeEvent<HTMLSelectElement>) => {
  event.target.blur();
  action(event.target.value);
};

export type DismissedFrom = "keyboard" | "pointer";
export type Dismiss = (from: DismissedFrom) => void;

export const dismissedByClick = (dismiss: Dismiss) => (event: React.MouseEvent) => dismiss(isPointerClick(event) ? "pointer" : "keyboard");

export const dismissedByEscape = (dismiss: Dismiss) => closingOnEscape(() => dismiss("keyboard"));

export function useKeysBackToOpener(close: () => void) {
  const opener = useRef<HTMLButtonElement>(null);
  const [openerIsOwedTheKeys, setOpenerIsOwedTheKeys] = useState(false);
  useEffect(() => {
    if (!openerIsOwedTheKeys) return;
    opener.current?.focus();
    setOpenerIsOwedTheKeys(false);
  }, [openerIsOwedTheKeys]);
  const dismiss: Dismiss = (from) => {
    setOpenerIsOwedTheKeys(from === "keyboard");
    close();
  };
  return { opener, dismiss };
}
