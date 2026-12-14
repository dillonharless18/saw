import { useId } from "react";

import type { ProposalView } from "../bridge";
import { openHeadline } from "../chat/cardWords";
import type { ProposalAnswers } from "../chat/ProposalCard";
import { AcceptOrReject, HearingSwitch, NotApplied, VariationTabs } from "../chat/proposalAnswers";

interface ProposalBarProps extends ProposalAnswers {
  open: ProposalView;
  stillWriting: boolean;
}

export function ProposalBar({ open, stillWriting, onAccept, onReject, onHear, onPick }: ProposalBarProps) {
  const statusId = useId();
  return (
    <section className={`proposal-bar${stillWriting ? " is-writing" : ""}`} aria-label="Proposal">
      <span id={statusId} className="proposal-bar-status" aria-live="polite">
        {openHeadline(stillWriting, open.variations.length, open.notApplied === null)}
      </span>
      <HearingSwitch hearing={open.hearing} onHear={onHear} />
      {open.variations.length > 1 && <VariationTabs open={open} onPick={onPick} />}
      <AcceptOrReject stillWriting={stillWriting} statusId={statusId} onAccept={onAccept} onReject={onReject} />
      {open.notApplied !== null && <NotApplied reason={open.notApplied} />}
    </section>
  );
}
