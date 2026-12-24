import type { ReactNode } from "react";

import type { KindOfChangeView, LyricsCard, ProposalView } from "../bridge";
import { StepList } from "./ChatParts";
import type { AcceptedCard, ClosedCard, Entry, SettingsChange } from "./entries";
import { LyricsCards, type LyricsEditing } from "./LyricsCardView";
import { ProposalCard, type ProposalAnswers } from "./ProposalCard";
import { QuestionCards } from "./QuestionCardView";
import { ChecklistView } from "./ChecklistView";
import { SaidText, SentParts } from "./QuoteParts";
import { LookedAtWindow, SentPictures } from "./PictureParts";
import { ExportedCards } from "./ExportedCards";

interface CurrentEntryProps {
  kinds: readonly KindOfChangeView[];
  entry: Entry;
  open: ProposalView | null;
  acceptedCard(id: number): AcceptedCard | undefined;
  closedCard(id: number): ClosedCard;
  onBringBack(id: number): void;
  answers: ProposalAnswers;
  settingsCard(changes: readonly SettingsChange[]): ReactNode;
  rememberCards(ids: readonly number[] | undefined): ReactNode;
  coloursCards(ids: readonly number[] | undefined): ReactNode;
  onShowInFinder(path: string): void;
  lyrics: readonly LyricsCard[];
  lyricsEditing: LyricsEditing;
  onCarryOn: (() => void) | null;
  stillWriting: boolean;
  inRoll: boolean;
}

export function CurrentEntry({ kinds, entry, open, acceptedCard, closedCard, onBringBack, answers, settingsCard, rememberCards, coloursCards, onShowInFinder, lyrics, lyricsEditing, onCarryOn, stillWriting, inRoll }: CurrentEntryProps) {
  const { proposal } = entry;
  return (
    <div data-entry className={`chat-entry from-${entry.from}`}>
      <SentPictures pictures={entry.pictures} />
      {entry.parts ? <SentParts parts={entry.parts} /> : <SaidText from={entry.from} text={entry.text} />}
      <ChecklistView checklist={entry.checklist} />
      {proposal && (
        <ProposalCard
          kinds={kinds}
          open={open?.id === proposal.id ? open : null}
          accepted={acceptedCard(proposal.id)}
          closed={closedCard(proposal.id)}
          onBringBack={() => onBringBack(proposal.id)}
          stillWriting={stillWriting}
          inRoll={inRoll}
          {...answers}
        />
      )}
      {settingsCard(entry.settings ?? [])}
      <LyricsCards ids={entry.lyrics} lyrics={lyrics} editing={lyricsEditing} />
      <QuestionCards cards={entry.questions} onAnswer={null} />
      {rememberCards(entry.remembered)}
      {coloursCards(entry.coloursCards)}
      <LookedAtWindow pictures={entry.lookedAt} />
      <ExportedCards exported={entry.exported} onShowInFinder={onShowInFinder} />
      <StepList steps={entry.steps} />
      {entry.offersCarryOn && onCarryOn && (
        <button type="button" className="primary" onClick={onCarryOn}>
          Carry on
        </button>
      )}
    </div>
  );
}

export function StillOpen({ kinds, proposal, answers, inRoll }: { kinds: readonly KindOfChangeView[]; proposal: ProposalView; answers: ProposalAnswers; inRoll: boolean }) {
  return (
    <div data-entry className="chat-entry from-notice">
      This proposal is still open.
      <ProposalCard kinds={kinds} open={proposal} accepted={undefined} inRoll={inRoll} {...answers} />
    </div>
  );
}
