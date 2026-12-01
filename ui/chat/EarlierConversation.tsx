import { memo } from "react";

import type { KindOfChangeView, PastProposal, SavedChatEntry, SetAsideView } from "../bridge";
import { closedCardOf, howAccepted, NO_ROWS_SEEN, NOT_KEPT, pastStanding, type ClosedCard, type RowsSeen } from "./entries";
import { NO_ANSWERS, nothing, ProposalCard } from "./ProposalCard";
import { SettingsCard } from "./SettingsCard";

export interface KeptFromEarlier {
  setAside: readonly SetAsideView[];
  broughtBack: ReadonlySet<number>;
  seen: RowsSeen;
  onBringBack(id: number): void;
}

export const NOTHING_KEPT: KeptFromEarlier = { setAside: [], broughtBack: new Set(), seen: NO_ROWS_SEEN, onBringBack: nothing };

const closedCardFor = (proposal: PastProposal, kept: KeptFromEarlier): ClosedCard =>
  proposal.outcome === "setaside" ? closedCardOf(proposal.id, kept.setAside, kept.broughtBack, kept.seen) : NOT_KEPT;

const bringBackFor = (proposal: PastProposal, kept: KeptFromEarlier) =>
  proposal.outcome === "setaside" ? () => kept.onBringBack(proposal.id) : nothing;

interface EarlierEntryProps {
  entry: SavedChatEntry;
  kinds: readonly KindOfChangeView[];
  kept: KeptFromEarlier;
}

function EarlierEntry({ entry, kinds, kept }: EarlierEntryProps) {
  const { proposal } = entry;
  return (
    <div data-entry className={`chat-entry from-${entry.from} is-earlier`}>
      {entry.text}
      {proposal && (
        <ProposalCard
          past
          kinds={kinds}
          open={null}
          accepted={howAccepted(proposal)}
          closed={closedCardFor(proposal, kept)}
          onBringBack={bringBackFor(proposal, kept)}
          {...NO_ANSWERS}
        />
      )}
      {entry.settings?.map((change, index) => (
        <SettingsCard key={index} change={change} standing={pastStanding(change)} onUndo={nothing} />
      ))}
    </div>
  );
}

interface EarlierProps {
  earlier: SavedChatEntry[] | null;
  kinds: readonly KindOfChangeView[];
  kept: KeptFromEarlier;
}

export const sameKinds = (a: readonly KindOfChangeView[], b: readonly KindOfChangeView[]) =>
  a.length === b.length && a.every((kind, place) => kind.kind === b[place].kind && kind.wording === b[place].wording);

const sameSetAside = (a: readonly SetAsideView[], b: readonly SetAsideView[]) => a === b || JSON.stringify(a) === JSON.stringify(b);

const sameKept = (a: KeptFromEarlier, b: KeptFromEarlier) =>
  sameSetAside(a.setAside, b.setAside) && a.broughtBack === b.broughtBack && a.seen === b.seen && a.onBringBack === b.onBringBack;

const unchanged = (before: EarlierProps, after: EarlierProps) =>
  before.earlier === after.earlier && sameKinds(before.kinds, after.kinds) && sameKept(before.kept, after.kept);

export const EarlierConversation = memo(function EarlierConversation({ earlier, kinds, kept }: EarlierProps) {
  return earlier?.map((entry, index) => <EarlierEntry key={index} entry={entry} kinds={kinds} kept={kept} />);
}, unchanged);
