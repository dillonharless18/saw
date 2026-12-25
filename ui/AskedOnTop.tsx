import { useEffect, useState, type ReactNode } from "react";

const holdingTheKeys = () => (document.activeElement instanceof HTMLElement && document.activeElement !== document.body ? document.activeElement : null);

function useKeysBackOnceAnswered() {
  const [heldWhenAsked] = useState(holdingTheKeys);
  useEffect(
    () => () => {
      if (holdingTheKeys() === null) heldWhenAsked?.focus();
    },
    [heldWhenAsked],
  );
}

export function AskedOnTop({ children }: { children: ReactNode }) {
  useKeysBackOnceAnswered();
  return <div className="dialog-backdrop asked-on-top">{children}</div>;
}
