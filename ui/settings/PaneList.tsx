import { useEffect, useRef, type KeyboardEvent } from "react";

import { SETTINGS_PANES, paneAfterKey, type SettingsPane } from "./settingsPanes";

interface PaneListProps {
  picked: SettingsPane;
  onPick(pane: SettingsPane): void;
  raised: number;
  entryId(pane: SettingsPane): string;
  panelId: string;
}

export function PaneList({ picked, onPick, raised, entryId, panelId }: PaneListProps) {
  const entries = useRef(new Map<SettingsPane, HTMLButtonElement>());

  useEffect(() => {
    entries.current.get(picked)?.focus();
  }, [picked, raised]);

  const onKey = (event: KeyboardEvent) => {
    const next = paneAfterKey(picked, event.key);
    if (next === null) return;
    event.preventDefault();
    onPick(next);
  };
  return (
    <div role="tablist" aria-label="Panes" aria-orientation="vertical" className="settings-panes" onKeyDown={onKey}>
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
