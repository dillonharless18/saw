import { createContext, use, useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";

import { useSteady } from "./useSteady";

type CountDeepDialogs = (by: 1 | -1) => void;

const DeepDialogsUp = createContext<CountDeepDialogs>(() => {});

const AQuestionIsAsked = createContext(false);

export function DialogsOverTheWindow({ count, questionAsked, children }: { count: CountDeepDialogs; questionAsked: boolean; children: ReactNode }) {
  return (
    <DeepDialogsUp value={count}>
      <AQuestionIsAsked value={questionAsked}>{children}</AQuestionIsAsked>
    </DeepDialogsUp>
  );
}

export function useDeepDialogCount() {
  const [up, setUp] = useState(0);
  const count = useCallback<CountDeepDialogs>((by) => setUp((now) => now + by), []);
  return { deepDialogUp: up > 0, count };
}

export function useDrawnOverTheWindow<Closing extends unknown[]>(onClose: (...closing: Closing) => void) {
  const count = useSteady(use(DeepDialogsUp));
  const underAQuestion = use(AQuestionIsAsked);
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
    drawOverTheWindow: (dialog: ReactNode) => createPortal(<div inert={underAQuestion}>{dialog}</div>, document.body),
  };
}
