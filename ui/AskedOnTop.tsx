import { useEffect, useRef, useState, type ReactNode } from "react";

const keysOwedByQuestion = new WeakMap<Element, HTMLElement | null>();

const holdingTheKeys = () => (document.activeElement instanceof HTMLElement && document.activeElement !== document.body ? document.activeElement : null);

const questionHolding = (keys: HTMLElement) => keys.closest(".asked-on-top");

function owedTheKeysWhenAsked() {
  const holding = holdingTheKeys();
  const askedBefore = holding && questionHolding(holding);
  return askedBefore && keysOwedByQuestion.has(askedBefore) ? keysOwedByQuestion.get(askedBefore)! : holding;
}

function useKeysBackOnceAnswered() {
  const question = useRef<HTMLDivElement>(null);
  const [owedTheKeys] = useState(owedTheKeysWhenAsked);
  useEffect(() => {
    if (question.current) keysOwedByQuestion.set(question.current, owedTheKeys);
    return () => {
      if (holdingTheKeys() === null && owedTheKeys?.isConnected) owedTheKeys.focus();
    };
  }, [owedTheKeys]);
  return question;
}

export function AskedOnTop({ children }: { children: ReactNode }) {
  const question = useKeysBackOnceAnswered();
  return (
    <div ref={question} className="dialog-backdrop asked-on-top">
      {children}
    </div>
  );
}
