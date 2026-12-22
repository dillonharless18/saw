import { useEffect, useId, useMemo, useRef, useState, type KeyboardEvent, type ReactNode } from "react";

import type { Bridge } from "../bridge";
import type { Spent } from "../model/usage";
import { AiAppsPane, type ConnectBridge } from "../connect/AiAppsPane";
import { AppearancePane, type AppearanceBridge } from "./AppearancePane";
import { BeatboxPane, type BeatboxBridge } from "./beatbox/BeatboxPane";
import { ClaudePane, type ClaudeBridge } from "./ClaudePane";
import { FIRST_PANE, paneAfterKey, SETTINGS_PANES, SETTINGS_TITLE, TEACHING_PANE, type SettingsPane } from "./settingsPanes";
import { SoundPane, type SoundBridge } from "./SoundPane";
import { SwitchRow } from "./SwitchRow";
import type { KeptSwitch } from "./useKeptSwitch";

export type SettingsBridge = ConnectBridge &
  SoundBridge &
  AppearanceBridge &
  BeatboxBridge &
  ClaudeBridge &
  Pick<Bridge, "askingBeforeDiscarding" | "setAskingBeforeDiscarding" | "onAskingBeforeDiscarding">;

export interface SettingsWindowProps {
  bridge: SettingsBridge;
  spent: Spent;
  raised: number;
  startOn?: SettingsPane;
  onTake?: boolean;
  onClose(): void;
}

export function SettingsWindow({ bridge, spent, raised, startOn = FIRST_PANE, onTake = false, onClose }: SettingsWindowProps) {
  const titleId = useId();
  const ids = useId();
  const [pane, setPane] = useState<SettingsPane>(startOn);
  const dialog = useRef<HTMLElement>(null);

  useEffect(() => dialog.current?.focus(), [raised]);

  const tabId = (shown: SettingsPane) => `${ids}-tab-${SETTINGS_PANES.indexOf(shown)}`;
  const panelId = `${ids}-panel`;

  return (
    <div className="dialog-backdrop">
      <section ref={dialog} role="dialog" aria-modal="true" aria-labelledby={titleId} className={pane === TEACHING_PANE ? "dialog settings-window is-wide" : "dialog settings-window"} tabIndex={-1}>
        <h2 id={titleId}>{SETTINGS_TITLE}</h2>
        <PaneTabs pane={pane} onPane={setPane} tabId={tabId} panelId={panelId} />
        <div key={pane} role="tabpanel" id={panelId} aria-labelledby={tabId(pane)} className="settings-pane">
          <Pane pane={pane} bridge={bridge} spent={spent} onTake={onTake} />
        </div>
        <footer className="settings-footer">
          <button type="button" className="primary" onClick={onClose}>
            Done
          </button>
        </footer>
      </section>
    </div>
  );
}

interface PaneTabsProps {
  pane: SettingsPane;
  onPane(pane: SettingsPane): void;
  tabId(pane: SettingsPane): string;
  panelId: string;
}

function PaneTabs({ pane, onPane, tabId, panelId }: PaneTabsProps) {
  const tabs = useRef(new Map<SettingsPane, HTMLButtonElement>());
  const onTabKey = (event: KeyboardEvent) => {
    const next = paneAfterKey(pane, event.key);
    if (next === null) return;
    event.preventDefault();
    onPane(next);
    tabs.current.get(next)?.focus();
  };
  return (
    <div role="tablist" aria-label="Panes" className="segmented settings-tabs" onKeyDown={onTabKey}>
      {SETTINGS_PANES.map((each) => (
        <button
          key={each}
          ref={(tab) => {
            if (tab) tabs.current.set(each, tab);
          }}
          type="button"
          role="tab"
          id={tabId(each)}
          aria-selected={each === pane}
          aria-controls={panelId}
          tabIndex={each === pane ? 0 : -1}
          onClick={() => onPane(each)}
        >
          {each}
        </button>
      ))}
    </div>
  );
}

function Pane({ pane, bridge, spent, onTake }: { pane: SettingsPane; bridge: SettingsBridge; spent: Spent; onTake: boolean }) {
  const asking = useMemo<KeptSwitch>(
    () => ({
      read: () => bridge.askingBeforeDiscarding(),
      write: (on) => bridge.setAskingBeforeDiscarding(on),
      heard: (callback) => bridge.onAskingBeforeDiscarding(callback),
    }),
    [bridge],
  );
  const panes: Record<SettingsPane, () => ReactNode> = {
    General: () => (
      <SwitchRow kept={asking} label="Ask Before Discarding a Proposal">
        When an edit of yours would set aside a proposal Claude has open, SAW asks first.
      </SwitchRow>
    ),
    Sound: () => <SoundPane bridge={bridge} />,
    Appearance: () => <AppearancePane bridge={bridge} />,
    Beatbox: () => <BeatboxPane bridge={bridge} onTake={onTake} />,
    Claude: () => <ClaudePane bridge={bridge} spent={spent} />,
    "AI Apps": () => <AiAppsPane bridge={bridge} />,
  };
  return panes[pane]();
}
