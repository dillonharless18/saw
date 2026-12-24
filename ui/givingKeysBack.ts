import { useEffect, useRef, useState, type RefObject } from "react";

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

type DismissedFrom = "keyboard" | "pointer";
export type Dismiss = (from: DismissedFrom) => void;

export const dismissingOnClick = (dismiss: Dismiss) => (event: React.MouseEvent) => dismiss(isPointerClick(event) ? "pointer" : "keyboard");

export const dismissingOnEscape = (dismiss: Dismiss) => closingOnEscape(() => dismiss("keyboard"));

export function useKeysBackOnceDrawn(owner: RefObject<HTMLElement | null>) {
  const [ownerIsOwedTheKeys, setOwnerIsOwedTheKeys] = useState(false);
  useEffect(() => {
    if (!ownerIsOwedTheKeys) return;
    owner.current?.focus();
    setOwnerIsOwedTheKeys(false);
  }, [ownerIsOwedTheKeys, owner]);
  return () => setOwnerIsOwedTheKeys(true);
}

export function useKeysBackToOpener(close: () => void) {
  const opener = useRef<HTMLButtonElement>(null);
  const giveTheKeysBack = useKeysBackOnceDrawn(opener);
  const dismiss: Dismiss = (from) => {
    if (from === "keyboard") giveTheKeysBack();
    close();
  };
  return { opener, dismiss };
}
