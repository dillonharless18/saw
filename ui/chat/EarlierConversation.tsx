import { memo } from "react";

import type { SavedChatEntry } from "../bridge";
import { howAccepted, pastStanding } from "./entries";
import { NO_ANSWERS, nothing, ProposalCard } from "./ProposalCard";
import { SettingsCard } from "./SettingsCard";

function EarlierEntry({ entry }: { entry: SavedChatEntry }) {
  const { proposal } = entry;
  return (
    <div data-entry className={`chat-entry from-${entry.from} is-earlier`}>
      {entry.text}
      {proposal && <ProposalCard past open={null} accepted={howAccepted(proposal)} {...NO_ANSWERS} />}
      {entry.settings?.map((change, index) => (
        <SettingsCard key={index} change={change} standing={pastStanding(change)} onUndo={nothing} />
      ))}
    </div>
  );
}

export const EarlierConversation = memo(function EarlierConversation({ earlier }: { earlier: SavedChatEntry[] | null }) {
  return earlier?.map((entry, index) => <EarlierEntry key={index} entry={entry} />);
});
