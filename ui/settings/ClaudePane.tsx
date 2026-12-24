import { useId, useMemo } from "react";

import type { Bridge } from "../bridge";
import { SpentSummary } from "../chat/SpentSummary";
import type { Spent } from "../model/usage";
import { BrainChoice, type BrainBridge } from "./BrainChoice";
import { SwitchRow } from "./SwitchRow";
import type { KeptSwitch } from "./useKeptSwitch";

export type ClaudeBridge = BrainBridge & Pick<Bridge, "smallJobsCheaper" | "setSmallJobsCheaper">;

export function ClaudePane({ bridge, spent }: { bridge: ClaudeBridge; spent: Spent }) {
  const smallJobs = useMemo<KeptSwitch>(
    () => ({ read: () => bridge.smallJobsCheaper(), write: (on) => bridge.setSmallJobsCheaper(on) }),
    [bridge],
  );
  const costHeading = useId();
  return (
    <>
      <section aria-labelledby={costHeading} className="claude-cost settings-group">
        <h3 id={costHeading}>What Claude Has Cost</h3>
        <SpentSummary label="This session" name="What Claude cost this session" spent={spent} />
      </section>
      <BrainChoice bridge={bridge} />
      <SwitchRow kept={smallJobs} label="Cheaper Model for Small Jobs">
        Small jobs, such as looking up a word's stress or summarising an old chat, use a cheaper model (Claude Haiku 5.5).
      </SwitchRow>
    </>
  );
}
