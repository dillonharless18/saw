import { useEffect, useId, useMemo, useRef, useState, type KeyboardEvent, type ReactNode } from "react";

import type { Bridge } from "../bridge";
import { AiAppsPane, type ConnectBridge } from "../connect/AiAppsPane";
import { AppearancePane, type AppearanceBridge } from "./AppearancePane";
import { BeatboxPane, type BeatboxBridge } from "./beatbox/BeatboxPane";
import { FIRST_PANE, paneAfterKey, SETTINGS_PANES, SETTINGS_TITLE, TEACHING_PANE, type SettingsPane } from "./settingsPanes";
import { SoundPane, type SoundBridge } from "./SoundPane";
import { useKeptSwitch, type KeptSwitch } from "./useKeptSwitch";

export type SettingsBridge = ConnectBridge &
  SoundBridge &
  AppearanceBridge &
  BeatboxBridge &
  Pick<
    Bridge,
    "askingBeforeDiscarding" | "setAskingBeforeDiscarding" | "onAskingBeforeDiscarding" | "undoingClaudesMixChanges" | "setUndoingClaudesMixChanges"
  >;

export interface SettingsWindowProps {
  bridge: SettingsBridge;
  raised: number;
  startOn?: SettingsPane;
  onTake?: boolean;
  onClose(): void;
}

export function SettingsWindow({ bridge, raised, startOn = FIRST_PANE, onTake = false, onClose }: SettingsWindowProps) {
  const titleId = useId();
  const ids = useId();
  const [pane, setPane] = useState<SettingsPane>(startOn);
  const dialog = useRef<HTMLElement>(null);
  const tabs = useRef(new Map<SettingsPane, HTMLButtonElement>());

  useEffect(() => dialog.current?.focus(), [raised]);

  const tabId = (shown: SettingsPane) => `${ids}-tab-${SETTINGS_PANES.indexOf(shown)}`;
  const panelId = `${ids}-panel`;

  const onTabKey = (event: KeyboardEvent) => {
    const next = paneAfterKey(pane, event.key);
    if (next === null) return;
    event.preventDefault();
    setPane(next);
    tabs.current.get(next)?.focus();
  };

  return (
    <div className="dialog-backdrop">
      <section ref={dialog} role="dialog" aria-modal="true" aria-labelledby={titleId} className={pane === TEACHING_PANE ? "dialog settings-window is-wide" : "dialog settings-window"} tabIndex={-1}>
        <h2 id={titleId}>{SETTINGS_TITLE}</h2>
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
              onClick={() => setPane(each)}
            >
              {each}
            </button>
          ))}
        </div>
        <div role="tabpanel" id={panelId} aria-labelledby={tabId(pane)} className="settings-pane">
          <Pane key={pane} pane={pane} bridge={bridge} onTake={onTake} />
        </div>
        <div className="dialog-actions">
          <button type="button" className="primary" onClick={onClose}>
            Done
          </button>
        </div>
      </section>
    </div>
  );
}

function Pane({ pane, bridge, onTake }: { pane: SettingsPane; bridge: SettingsBridge; onTake: boolean }) {
  const asking = useMemo<KeptSwitch>(
    () => ({
      read: () => bridge.askingBeforeDiscarding(),
      write: (on) => bridge.setAskingBeforeDiscarding(on),
      heard: (callback) => bridge.onAskingBeforeDiscarding(callback),
    }),
    [bridge],
  );
  const mixUndo = useMemo<KeptSwitch>(
    () => ({ read: () => bridge.undoingClaudesMixChanges(), write: (on) => bridge.setUndoingClaudesMixChanges(on) }),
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
    Claude: () => (
      <SwitchRow kept={mixUndo} label="Undo Claude's Mix Changes">
        Command-Z takes back each mute, solo and volume change Claude makes. Off, Claude says what it set instead.
      </SwitchRow>
    ),
    "AI Apps": () => <AiAppsPane bridge={bridge} />,
  };
  return panes[pane]();
}

function SwitchRow({ kept, label, children }: { kept: KeptSwitch; label: string; children: ReactNode }) {
  const hintId = useId();
  const { on, failed, set } = useKeptSwitch(kept);
  return (
    <>
      {on !== null && (
        <label className="dialog-check">
          <input type="checkbox" checked={on} aria-describedby={hintId} onChange={(event) => set(event.target.checked)} />
          {label}
        </label>
      )}
      <p id={hintId} className="settings-hint">
        {children}
      </p>
      {failed !== null && <p role="alert">{failed}</p>}
    </>
  );
}
