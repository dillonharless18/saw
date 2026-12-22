import { useId, useMemo } from "react";

import type { Bridge } from "../bridge";
import { SpentSummary } from "../chat/SpentSummary";
import type { Spent } from "../model/usage";
import { BrainChoice, type BrainBridge } from "./BrainChoice";
import { ChatOnReopenChoice, type ChatOnReopenBridge } from "./ChatOnReopenChoice";
import { PreferencesList, type PreferencesBridge } from "./PreferencesList";
import { SwitchRow, SwitchRowView } from "./SwitchRow";
import { useKeptSwitch, type KeptSwitch } from "./useKeptSwitch";

type ClaudeSwitches = "undoingClaudesMixChanges" | "setUndoingClaudesMixChanges" | "rememberingPreferences" | "setRememberingPreferences" | "smallJobsCheaper" | "setSmallJobsCheaper";

export type ClaudeBridge = PreferencesBridge & BrainBridge & ChatOnReopenBridge & Pick<Bridge, ClaudeSwitches>;

export function ClaudePane({ bridge, spent }: { bridge: ClaudeBridge; spent: Spent }) {
  const mixUndo = useMemo<KeptSwitch>(
    () => ({ read: () => bridge.undoingClaudesMixChanges(), write: (on) => bridge.setUndoingClaudesMixChanges(on) }),
    [bridge],
  );
  const smallJobs = useMemo<KeptSwitch>(
    () => ({ read: () => bridge.smallJobsCheaper(), write: (on) => bridge.setSmallJobsCheaper(on) }),
    [bridge],
  );
  const costHeading = useId();
  const remembering = useKeptSwitch(
    useMemo<KeptSwitch>(() => ({ read: () => bridge.rememberingPreferences(), write: (on) => bridge.setRememberingPreferences(on) }), [bridge]),
  );
  return (
    <>
      <BrainChoice bridge={bridge} />
      <SwitchRow kept={smallJobs} label="Cheaper Model for Small Jobs">
        Small jobs, such as looking up a word's stress or summarising an old chat, use a cheaper model (Claude Haiku 5.5).
      </SwitchRow>
      <ChatOnReopenChoice bridge={bridge} />
      <SwitchRow kept={mixUndo} label="Undo Claude's Mix Changes">
        Command-Z takes back each mute, solo and volume change Claude makes. Off, Claude says what it set instead.
      </SwitchRow>
      <div className="settings-group">
        <SwitchRowView shown={remembering} label="Remember My Preferences">
          Claude is sent the preferences below with each message, and may offer to remember more: nothing is kept without your yes. Off,
          Claude is sent none and leans on its own knowledge of music.
        </SwitchRowView>
        {remembering.on !== null && <PreferencesList bridge={bridge} remembering={remembering.on} />}
      </div>
      <section aria-labelledby={costHeading} className="claude-cost settings-group">
        <h3 id={costHeading}>What Claude Has Cost</h3>
        <SpentSummary label="This session" name="What Claude cost this session" spent={spent} />
      </section>
    </>
  );
}
