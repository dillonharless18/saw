import { memo } from "react";

import type { PastProposal, PastSettingsChange, SavedChatEntry } from "../bridge";
import type { AcceptedCard, Standing } from "./entries";
import { NO_ANSWERS, nothing, ProposalCard } from "./ProposalCard";
import { SettingsCard } from "./SettingsCard";

type PastAccepted = Extract<PastProposal, { outcome: "accepted" }>;

export const pastStanding = ({ undone }: PastSettingsChange | PastAccepted): Standing => (undone ? "gone" : "buried");

export const howAccepted = (proposal: PastProposal): AcceptedCard | undefined =>
  proposal.outcome === "accepted"
    ? { variation: proposal.variation, added: proposal.added, standing: pastStanding(proposal) }
    : undefined;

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
