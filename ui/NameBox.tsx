import { useRef, useState } from "react";

import type { LeftAsItIs } from "./bridge";

const KEY_CODE_WHILE_COMPOSING = 229;

export const isComposing = (event: React.KeyboardEvent) =>
  event.nativeEvent.isComposing || event.keyCode === KEY_CODE_WHILE_COMPOSING;

export type Typed = string | LeftAsItIs;

export interface NameBoxProps {
  name: string;
  label: string;
  className: string;
  onDone(typed: Typed): Promise<boolean>;
}

export function NameBox({ name, label, className, onDone }: NameBoxProps) {
  const [draft, setDraft] = useState(name);
  const box = useRef<HTMLInputElement>(null);
  const typingOver = useRef(false);
  const finish = async (typed: Typed) => {
    if (typingOver.current) return;
    typingOver.current = true;
    if (await onDone(typed)) return;
    typingOver.current = false;
    box.current?.focus();
  };
  return (
    <input
      ref={box}
      className={className}
      aria-label={label}
      autoFocus
      onFocus={(event) => event.currentTarget.select()}
      value={draft}
      onChange={(event) => setDraft(event.target.value)}
      onBlur={() => finish(draft)}
      onKeyDown={(event) => {
        if (isComposing(event)) return;
        if (event.key === "Enter") finish(draft);
        else if (event.key === "Escape") finish(null);
      }}
    />
  );
}

const isSameName = (typed: string, name: string) => typed.trim() === name;

export const renamedUnlessKept =
  (name: string, rename: (typed: string) => Promise<boolean>, whenDone: () => void) =>
  async (typed: Typed): Promise<boolean> => {
    const done = typed === null || isSameName(typed, name) || (await rename(typed));
    if (done) whenDone();
    return done;
  };
