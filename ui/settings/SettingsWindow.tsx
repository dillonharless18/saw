import { useId, useState, type ReactNode } from "react";

import type { Spent } from "../model/usage";
import type { TryColoursOn } from "../useColourTheme";
import { AiAppsPane, type ConnectBridge } from "../connect/AiAppsPane";
import { OPENS_TEACH_YOUR_SOUNDS } from "../teachSounds/teachSoundsState";
import { AppearancePane, type AppearanceBridge } from "./AppearancePane";
import { ClaudePane, type ClaudeBridge } from "./ClaudePane";
import { ClaudesMemoryPane, type ClaudesMemoryBridge } from "./ClaudesMemoryPane";
import { GeneralPane, type GeneralBridge } from "./GeneralPane";
import { PaneList } from "./PaneList";
import { FIRST_PANE, SETTINGS_NAME, SETTINGS_PANES, type SettingsPane } from "./settingsPanes";
import { SoundPane, type SoundBridge } from "./SoundPane";
import { WordStressesPane, type WordStressesBridge } from "./WordStressesPane";

export type SettingsBridge = ConnectBridge &
  SoundBridge &
  AppearanceBridge &
  ClaudeBridge &
  ClaudesMemoryBridge &
  WordStressesBridge &
  GeneralBridge;

export interface SettingsWindowProps {
  bridge: SettingsBridge;
  spent: Spent;
  raised: number;
  onTryColoursOn: TryColoursOn;
  onTeachSounds(): void;
  onClose(): void;
}

export function SettingsWindow({ bridge, spent, raised, onTryColoursOn, onTeachSounds, onClose }: SettingsWindowProps) {
  const nameId = useId();
  const ids = useId();
  const [pane, setPane] = useState<SettingsPane>(FIRST_PANE);

  const entryId = (shown: SettingsPane) => `${ids}-entry-${SETTINGS_PANES.indexOf(shown)}`;
  const panelId = `${ids}-panel`;

  return (
    <div className="dialog-backdrop leaves-the-window-true">
      <section role="dialog" aria-modal="true" aria-labelledby={nameId} className="dialog settings-window">
        <div className="settings-list">
          <p id={nameId} className="settings-list-name">
            {SETTINGS_NAME}
          </p>
          <PaneList picked={pane} onPick={setPane} raised={raised} entryId={entryId} panelId={panelId} />
          <button type="button" className="settings-list-opens" onClick={onTeachSounds}>
            {OPENS_TEACH_YOUR_SOUNDS}
          </button>
        </div>
        <div className="settings-main">
          <h2 className="settings-title">{pane}</h2>
          <div key={pane} role="tabpanel" id={panelId} aria-labelledby={entryId(pane)} className="settings-pane">
            <Pane pane={pane} bridge={bridge} spent={spent} onTryColoursOn={onTryColoursOn} />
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

function Pane({ pane, bridge, spent, onTryColoursOn }: { pane: SettingsPane; bridge: SettingsBridge; spent: Spent; onTryColoursOn: TryColoursOn }) {
  const panes: Record<SettingsPane, () => ReactNode> = {
    General: () => <GeneralPane bridge={bridge} />,
    Sound: () => <SoundPane bridge={bridge} />,
    Appearance: () => <AppearancePane bridge={bridge} onTryColoursOn={onTryColoursOn} />,
    Claude: () => <ClaudePane bridge={bridge} spent={spent} />,
    "Claude's Memory": () => <ClaudesMemoryPane bridge={bridge} />,
    "Word Stresses": () => <WordStressesPane bridge={bridge} />,
    "AI Apps": () => <AiAppsPane bridge={bridge} />,
  };
  return panes[pane]();
}
