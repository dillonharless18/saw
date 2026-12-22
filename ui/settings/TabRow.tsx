import { useRef, type KeyboardEvent, type Ref } from "react";

import { tabAfterKey } from "./settingsPanes";

interface TabRowProps<T extends string> {
  label: string;
  className: string;
  tabs: readonly T[];
  picked: T;
  onPick(tab: T): void;
  tabId(tab: T): string;
  panelId: string;
  ref?: Ref<HTMLDivElement>;
}

export function TabRow<T extends string>({ label, className, tabs, picked, onPick, tabId, panelId, ref }: TabRowProps<T>) {
  const buttons = useRef(new Map<T, HTMLButtonElement>());
  const onKey = (event: KeyboardEvent) => {
    const next = tabAfterKey(tabs, picked, event.key);
    if (next === null) return;
    event.preventDefault();
    onPick(next);
    buttons.current.get(next)?.focus();
  };
  return (
    <div ref={ref} role="tablist" aria-label={label} className={className} onKeyDown={onKey}>
      {tabs.map((each) => (
        <button
          key={each}
          ref={(button) => {
            if (button) buttons.current.set(each, button);
          }}
          type="button"
          role="tab"
          id={tabId(each)}
          aria-selected={each === picked}
          aria-controls={panelId}
          tabIndex={each === picked ? 0 : -1}
          onClick={() => onPick(each)}
        >
          {each}
        </button>
      ))}
    </div>
  );
}
