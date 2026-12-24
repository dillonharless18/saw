import { useRef, type KeyboardEvent, type Ref } from "react";

import { SETTINGS_PANES, paneAfterKey, type SettingsPane } from "./settingsPanes";

export const CHOSEN_ENTRY = '[role="tab"][aria-selected="true"]';

interface PaneListProps {
  picked: SettingsPane;
  onPick(pane: SettingsPane): void;
  entryId(pane: SettingsPane): string;
  panelId: string;
  ref: Ref<HTMLDivElement>;
}

export function PaneList({ picked, onPick, entryId, panelId, ref }: PaneListProps) {
  const entries = useRef(new Map<SettingsPane, HTMLButtonElement>());
  const onKey = (event: KeyboardEvent) => {
    const next = paneAfterKey(picked, event.key);
    if (next === null) return;
    event.preventDefault();
    onPick(next);
    entries.current.get(next)?.focus();
  };
  return (
    <div ref={ref} role="tablist" aria-label="Panes" aria-orientation="vertical" className="settings-panes" onKeyDown={onKey}>
      {SETTINGS_PANES.map((each) => (
        <button
          key={each}
          ref={(entry) => {
            if (entry) entries.current.set(each, entry);
          }}
          type="button"
          role="tab"
          id={entryId(each)}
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
