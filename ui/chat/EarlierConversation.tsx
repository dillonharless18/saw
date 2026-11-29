import { memo } from "react";

import type { PastProposal, PastSettingsChange, SavedChatEntry } from "../bridge";
import type { Standing } from "./entries";
import { NO_ANSWERS, ProposalCard, type HowAccepted } from "./ProposalCard";
import { SettingsCard } from "./SettingsCard";

const nothing = () => {};

export const howAccepted = (proposal: PastProposal): HowAccepted | undefined =>
  proposal.outcome === "accepted" ? proposal : undefined;

export const pastStanding = (change: PastSettingsChange): Standing => (change.undone ? "gone" : "buried");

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
