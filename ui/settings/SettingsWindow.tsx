import { useEffect, useId, useRef, useState, type ReactNode } from "react";

import type { Spent } from "../model/usage";
import { AiAppsPane, type ConnectBridge } from "../connect/AiAppsPane";
import { AppearancePane, type AppearanceBridge } from "./AppearancePane";
import { BeatboxPane, type BeatboxBridge } from "./beatbox/BeatboxPane";
import { ClaudePane, type ClaudeBridge } from "./ClaudePane";
import { GeneralPane, type GeneralBridge } from "./GeneralPane";
import { FIRST_PANE, SETTINGS_PANES, SETTINGS_TITLE, TEACHING_PANE, type SettingsPane } from "./settingsPanes";
import { SoundPane, type SoundBridge } from "./SoundPane";
import { TabRow } from "./TabRow";

export type SettingsBridge = ConnectBridge &
  SoundBridge &
  AppearanceBridge &
  BeatboxBridge &
  ClaudeBridge &
  GeneralBridge;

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
        <TabRow<SettingsPane> label="Panes" className="segmented settings-tabs" tabs={SETTINGS_PANES} picked={pane} onPick={setPane} tabId={tabId} panelId={panelId} />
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

function Pane({ pane, bridge, spent, onTake }: { pane: SettingsPane; bridge: SettingsBridge; spent: Spent; onTake: boolean }) {
  const panes: Record<SettingsPane, () => ReactNode> = {
    General: () => <GeneralPane bridge={bridge} />,
    Sound: () => <SoundPane bridge={bridge} />,
    Appearance: () => <AppearancePane bridge={bridge} />,
    Beatbox: () => <BeatboxPane bridge={bridge} onTake={onTake} />,
    Claude: () => <ClaudePane bridge={bridge} spent={spent} />,
    "AI Apps": () => <AiAppsPane bridge={bridge} />,
  };
  return panes[pane]();
}
