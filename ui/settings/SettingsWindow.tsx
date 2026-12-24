import { useEffect, useId, useRef, useState, type ReactNode } from "react";

import type { Spent } from "../model/usage";
import { AiAppsPane, type ConnectBridge } from "../connect/AiAppsPane";
import { AppearancePane, type AppearanceBridge } from "./AppearancePane";
import { BeatboxPane, type BeatboxBridge } from "./beatbox/BeatboxPane";
import { ClaudePane, type ClaudeBridge } from "./ClaudePane";
import { ClaudesMemoryPane, type ClaudesMemoryBridge } from "./ClaudesMemoryPane";
import { GeneralPane, type GeneralBridge } from "./GeneralPane";
import { CHOSEN_ENTRY, PaneList } from "./PaneList";
import { FIRST_PANE, SETTINGS_PANES, SETTINGS_TITLE, type SettingsPane } from "./settingsPanes";
import { SoundPane, type SoundBridge } from "./SoundPane";

export type SettingsBridge = ConnectBridge &
  SoundBridge &
  AppearanceBridge &
  BeatboxBridge &
  ClaudeBridge &
  ClaudesMemoryBridge &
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
  const nameId = useId();
  const ids = useId();
  const [pane, setPane] = useState<SettingsPane>(startOn);
  const list = useRef<HTMLDivElement>(null);

  useEffect(() => list.current?.querySelector<HTMLElement>(CHOSEN_ENTRY)?.focus(), [raised]);

  const entryId = (shown: SettingsPane) => `${ids}-entry-${SETTINGS_PANES.indexOf(shown)}`;
  const panelId = `${ids}-panel`;

  return (
    <div className="dialog-backdrop">
      <section role="dialog" aria-modal="true" aria-labelledby={nameId} className="dialog settings-window">
        <div className="settings-list">
          <p id={nameId} className="settings-list-name">
            {SETTINGS_TITLE}
          </p>
          <PaneList ref={list} picked={pane} onPick={setPane} entryId={entryId} panelId={panelId} />
        </div>
        <div className="settings-main">
          <h2 className="settings-title">{pane}</h2>
          <div key={pane} role="tabpanel" id={panelId} aria-labelledby={entryId(pane)} className="settings-pane">
            <Pane pane={pane} bridge={bridge} spent={spent} onTake={onTake} />
          </div>
          <footer className="settings-footer">
            <button type="button" className="primary" onClick={onClose}>
              Done
            </button>
          </footer>
        </div>
      </section>
    </div>
  );
}

function Pane({ pane, bridge, spent, onTake }: { pane: SettingsPane; bridge: SettingsBridge; spent: Spent; onTake: boolean }) {
  const panes: Record<SettingsPane, () => ReactNode> = {
    General: () => <GeneralPane bridge={bridge} />,
    Sound: () => <SoundPane bridge={bridge} />,
    Appearance: () => <AppearancePane bridge={bridge} />,
    Claude: () => <ClaudePane bridge={bridge} spent={spent} />,
    "Claude's Memory": () => <ClaudesMemoryPane bridge={bridge} />,
    "AI Apps": () => <AiAppsPane bridge={bridge} />,
    Beatbox: () => <BeatboxPane bridge={bridge} onTake={onTake} />,
  };
  return panes[pane]();
}
