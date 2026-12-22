import { useId, useMemo, useRef, useState, type ReactNode } from "react";

import type { Bridge } from "../bridge";
import { SpentSummary } from "../chat/SpentSummary";
import type { Spent } from "../model/usage";
import { BrainChoice, type BrainBridge } from "./BrainChoice";
import { ChatOnReopenChoice, type ChatOnReopenBridge } from "./ChatOnReopenChoice";
import { PreferencesList, type PreferencesBridge } from "./PreferencesList";
import { CLAUDE_TABS, FIRST_CLAUDE_TAB, type ClaudeTab } from "./settingsPanes";
import { SwitchRow, SwitchRowView } from "./SwitchRow";
import { TabRow } from "./TabRow";
import { useKeptSwitch, type KeptSwitch } from "./useKeptSwitch";

type ClaudeSwitches = "rememberingPreferences" | "setRememberingPreferences" | "smallJobsCheaper" | "setSmallJobsCheaper";

export type ClaudeBridge = PreferencesBridge & BrainBridge & ChatOnReopenBridge & Pick<Bridge, ClaudeSwitches>;

export function ClaudePane({ bridge, spent }: { bridge: ClaudeBridge; spent: Spent }) {
  const ids = useId();
  const [tab, setTab] = useState<ClaudeTab>(FIRST_CLAUDE_TAB);
  const row = useRef<HTMLDivElement>(null);
  const tabId = (shown: ClaudeTab) => `${ids}-tab-${CLAUDE_TABS.indexOf(shown)}`;
  const panelId = `${ids}-panel`;

  const pick = (next: ClaudeTab) => {
    setTab(next);
    row.current?.scrollIntoView?.({ block: "start" });
  };

  const tabs: Record<ClaudeTab, () => ReactNode> = {
    Model: () => <ModelTab bridge={bridge} spent={spent} />,
    Memory: () => <MemoryTab bridge={bridge} />,
  };

  return (
    <>
      <TabRow ref={row} label="Claude settings" className="settings-subtabs" tabs={CLAUDE_TABS} picked={tab} onPick={pick} tabId={tabId} panelId={panelId} />
      <div key={tab} role="tabpanel" id={panelId} aria-labelledby={tabId(tab)} className="settings-subpane">
        {tabs[tab]()}
      </div>
    </>
  );
}

function ModelTab({ bridge, spent }: { bridge: ClaudeBridge; spent: Spent }) {
  const smallJobs = useMemo<KeptSwitch>(
    () => ({ read: () => bridge.smallJobsCheaper(), write: (on) => bridge.setSmallJobsCheaper(on) }),
    [bridge],
  );
  const costHeading = useId();
  return (
    <>
      <BrainChoice bridge={bridge} />
      <SwitchRow kept={smallJobs} label="Cheaper Model for Small Jobs">
        Small jobs, such as looking up a word's stress or summarising an old chat, use a cheaper model (Claude Haiku 5.5).
      </SwitchRow>
      <section aria-labelledby={costHeading} className="claude-cost settings-group">
        <h3 id={costHeading}>What Claude Has Cost</h3>
        <SpentSummary label="This session" name="What Claude cost this session" spent={spent} />
      </section>
    </>
  );
}

function MemoryTab({ bridge }: { bridge: ClaudeBridge }) {
  const remembering = useKeptSwitch(
    useMemo<KeptSwitch>(() => ({ read: () => bridge.rememberingPreferences(), write: (on) => bridge.setRememberingPreferences(on) }), [bridge]),
  );
  return (
    <>
      <ChatOnReopenChoice bridge={bridge} />
      <div className="settings-group">
        <SwitchRowView shown={remembering} label="Remember My Preferences">
          Claude is sent the preferences below with each message, and may offer to remember more: nothing is kept without your yes. Off,
          Claude is sent none and leans on its own knowledge of music.
        </SwitchRowView>
        {remembering.on !== null && <PreferencesList bridge={bridge} remembering={remembering.on} />}
      </div>
    </>
  );
}
