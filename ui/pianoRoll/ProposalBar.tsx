import { useId } from "react";

import type { ProposalView } from "../bridge";
import { openHeadlineOf } from "../chat/cardWords";
import { takesNothing } from "../chat/entries";
import { AcceptOrReject, HearingSwitch, NotApplied, VariationTabs, type ProposalAnswers } from "../chat/proposalAnswers";

interface ProposalBarProps extends Omit<ProposalAnswers, "onLeaveOut"> {
  open: ProposalView;
  stillWriting: boolean;
}

export function ProposalBar({ open, stillWriting, onAccept, onReject, onHear, onPick }: ProposalBarProps) {
  const statusId = useId();
  return (
    <section className={`proposal-bar${stillWriting ? " is-writing" : ""}`} aria-label="Proposal">
      <span id={statusId} className="proposal-bar-status" aria-live="polite">
        {openHeadlineOf(open, stillWriting)}
      </span>
      <HearingSwitch hearing={open.hearing} onHear={onHear} />
      {open.variations.length > 1 && <VariationTabs open={open} onPick={onPick} />}
      <AcceptOrReject stillWriting={stillWriting} statusId={statusId} acceptable={!takesNothing(open)} onAccept={onAccept} onReject={onReject} />
      {open.notApplied !== null && <NotApplied reason={open.notApplied} />}
    </section>
  );
}
