import { createContext, use, useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";

import { useSteady } from "./useSteady";

export type CountDeepDialogs = (by: 1 | -1) => void;

export const DeepDialogsUp = createContext<CountDeepDialogs>(() => {});

export function useDeepDialogCount() {
  const [up, setUp] = useState(0);
  const count = useCallback<CountDeepDialogs>((by) => setUp((now) => now + by), []);
  return { deepDialogUp: up > 0, count };
}

export function useDrawnOverTheWindow<Closing extends unknown[]>(onClose: (...closing: Closing) => void) {
  const count = useSteady(use(DeepDialogsUp));
  const counted = useRef(false);
  const letGo = useSteady(() => {
    if (!counted.current) return;
    counted.current = false;
    count(-1);
  });
  useEffect(() => {
    counted.current = true;
    count(1);
    return letGo;
  }, [count, letGo]);
  return {
    close: (...closing: Closing) => {
      letGo();
      onClose(...closing);
    },
    drawOverTheWindow: (dialog: ReactNode) => createPortal(dialog, document.body),
  };
}
