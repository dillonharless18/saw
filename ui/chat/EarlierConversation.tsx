import { memo } from "react";

import type { KindOfChangeView, LyricsCard, PastProposal, SavedChatEntry, SetAsideView } from "../bridge";
import { closedCardOf, howAccepted, NOT_KEPT, numberKept, pastStanding, type ClosedCard, type KeptCards } from "./entries";
import { LyricsCards, type LyricsEditing } from "./LyricsCardView";
import { SaidText } from "./QuoteParts";
import { SentPictures } from "./PictureParts";
import { NO_ANSWERS, nothing, ProposalCard } from "./ProposalCard";
import { StepList } from "./ChatParts";
import { ChecklistView } from "./ChecklistView";
import { SettingsCard } from "./SettingsCard";

export interface KeptFromEarlier extends KeptCards {
  onBringBack(id: number): void;
}

function closedCardFor(proposal: PastProposal, kept: KeptFromEarlier): ClosedCard {
  const id = numberKept(proposal);
  return id === null ? NOT_KEPT : closedCardOf(id, kept);
}

function bringBackFor(proposal: PastProposal, kept: KeptFromEarlier) {
  const id = numberKept(proposal);
  return id === null ? nothing : () => kept.onBringBack(id);
}

interface EarlierEntryProps {
  entry: SavedChatEntry;
  kinds: readonly KindOfChangeView[];
  kept: KeptFromEarlier;
  lyrics: readonly LyricsCard[];
  editing: LyricsEditing;
}

function EarlierEntry({ entry, kinds, kept, lyrics, editing }: EarlierEntryProps) {
  const { proposal } = entry;
  return (
    <div data-entry className={`chat-entry from-${entry.from} is-earlier`}>
      <SentPictures pictures={entry.pictures} />
      <SaidText from={entry.from} text={entry.text} />
      <ChecklistView checklist={entry.checklist} />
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
      <SettingsCard
        steps={(entry.settings ?? []).map((change, index) => ({
          key: index,
          lines: change.changes,
          standing: pastStanding(change),
          onUndo: nothing,
        }))}
      />
      <LyricsCards ids={entry.lyrics} lyrics={lyrics} editing={editing} />
      <StepList steps={entry.steps} />
    </div>
  );
}

interface EarlierProps {
  earlier: SavedChatEntry[] | null;
  kinds: readonly KindOfChangeView[];
  kept: KeptFromEarlier;
  lyrics: readonly LyricsCard[];
  editing: LyricsEditing;
}

export const sameKinds = (a: readonly KindOfChangeView[], b: readonly KindOfChangeView[]) =>
  a.length === b.length && a.every((kind, place) => kind.kind === b[place].kind && kind.wording === b[place].wording);

const sameSetAside = (a: readonly SetAsideView[], b: readonly SetAsideView[]) => a === b || JSON.stringify(a) === JSON.stringify(b);

const sameKept = (a: KeptFromEarlier, b: KeptFromEarlier) =>
  sameSetAside(a.setAside, b.setAside) && a.broughtBack === b.broughtBack && a.seen === b.seen && a.onBringBack === b.onBringBack;

const unchanged = (before: EarlierProps, after: EarlierProps) =>
  before.earlier === after.earlier &&
  sameKinds(before.kinds, after.kinds) &&
  sameKept(before.kept, after.kept) &&
  before.lyrics === after.lyrics &&
  before.editing === after.editing;

export const EarlierConversation = memo(function EarlierConversation({ earlier, kinds, kept, lyrics, editing }: EarlierProps) {
  return earlier?.map((entry, index) => <EarlierEntry key={index} entry={entry} kinds={kinds} kept={kept} lyrics={lyrics} editing={editing} />);
}, unchanged);
