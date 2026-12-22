import { useMemo } from "react";

import type { Bridge } from "../bridge";
import { SwitchRow } from "./SwitchRow";
import type { KeptSwitch } from "./useKeptSwitch";

export type GeneralBridge = Pick<
  Bridge,
  "askingBeforeDiscarding" | "setAskingBeforeDiscarding" | "onAskingBeforeDiscarding" | "undoingClaudesMixChanges" | "setUndoingClaudesMixChanges"
>;

export function GeneralPane({ bridge }: { bridge: GeneralBridge }) {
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
  return (
    <>
      <SwitchRow kept={asking} label="Ask Before Discarding a Proposal">
        When an edit of yours would set aside a proposal Claude has open, SAW asks first.
      </SwitchRow>
      <SwitchRow kept={mixUndo} label="Undo Claude's Mix Changes">
        Command-Z takes back each mute, solo and volume change Claude makes. Off, Claude says what it set instead.
      </SwitchRow>
    </>
  );
}
