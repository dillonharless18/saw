import type { KindOfChangeView, ProposalView } from "../bridge";
import { SettledCards, type SettledCardsAt } from "./cardKinds";
import { StepList } from "./ChatParts";
import type { Entry } from "./entries";
import { ProposalCard, type ProposalAnswers } from "./ProposalCard";
import { SaidText, SentParts } from "./QuoteParts";
import { SentPictures } from "./PictureParts";

interface CurrentEntryProps {
  entry: Entry;
  cardsAt: SettledCardsAt;
  onCarryOn: (() => void) | null;
}

export function CurrentEntry({ entry, cardsAt, onCarryOn }: CurrentEntryProps) {
  return (
    <div data-entry className={`chat-entry from-${entry.from}`}>
      <SentPictures pictures={entry.pictures} />
      {entry.parts ? <SentParts parts={entry.parts} /> : <SaidText from={entry.from} text={entry.text} />}
      <SettledCards cards={entry} at={cardsAt} />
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
