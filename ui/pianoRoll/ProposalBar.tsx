import { useId } from "react";

import type { ProposalView } from "../bridge";
import { openHeadlineOf } from "../chat/cardWords";
import { takesNothing } from "../chat/entries";
import { AcceptOrReject, HearingSwitch, NotApplied, VariationTabs, type ProposalAnswers } from "../chat/proposalAnswers";
import { acceptWords, SomeBars } from "../chat/someBars";

interface ProposalBarProps extends Omit<ProposalAnswers, "onLeaveOut"> {
  open: ProposalView;
  stillWriting: boolean;
}

export function ProposalBar({ open, stillWriting, onAccept, onReject, onHear, onPick, onOnlyBars, barsChoice }: ProposalBarProps) {
  const statusId = useId();
  return (
    <section className={`proposal-bar${stillWriting ? " is-writing" : ""}`} aria-label="Proposal">
      <span id={statusId} className="proposal-bar-status" aria-live="polite">
        {openHeadlineOf(open, stillWriting)}
      </span>
      <HearingSwitch hearing={open.hearing} onHear={onHear} />
      {open.variations.length > 1 && <VariationTabs open={open} onPick={onPick} />}
      {barsChoice && onOnlyBars && <SomeBars open={open} choice={barsChoice} onOnlyBars={onOnlyBars} />}
      <AcceptOrReject stillWriting={stillWriting} statusId={statusId} acceptable={!takesNothing(open)} acceptWords={acceptWords(open, barsChoice ?? null)} onAccept={onAccept} onReject={onReject} />
      {open.notApplied !== null && <NotApplied reason={open.notApplied} />}
    </section>
  );
}
