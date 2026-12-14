import type { Hearing, ProposalView } from "../bridge";
import { tabText } from "./cardWords";
import type { ProposalAnswers } from "./ProposalCard";

const SIDES: { side: Hearing; label: string }[] = [
  { side: "original", label: "Original" },
  { side: "proposal", label: "Proposal" },
];

export function VariationTabs({ open, onPick }: { open: ProposalView; onPick: ProposalAnswers["onPick"] }) {
  return (
    <div className="proposal-tabs" role="tablist" aria-label="Variations">
      {open.variations.map((variation, index) => (
        <button
          key={variation.label}
          type="button"
          role="tab"
          aria-selected={index === open.pickedForAll}
          className={index === open.pickedForAll ? "is-chosen" : undefined}
          onClick={() => onPick(null, index)}
        >
          {tabText(index, variation.label)}
        </button>
      ))}
    </div>
  );
}

export function HearingSwitch({ hearing, onHear }: { hearing: Hearing; onHear(side: Hearing): void }) {
  return (
    <div className="proposal-hearing" role="group" aria-label="Hear">
      <span className="muted small">Hear</span>
      {SIDES.map(({ side, label }) => (
        <button
          key={side}
          type="button"
          className={side === hearing ? "is-chosen" : undefined}
          aria-pressed={side === hearing}
          onClick={() => onHear(side)}
        >
          {label}
        </button>
      ))}
    </div>
  );
}

export const shortcutsInWords = (variations: number, stillWriting: boolean) =>
  `${stillWriting ? "" : "Enter accepts · "}Esc rejects · A switches what plays${variations > 1 ? ` · 1–${variations} pick a variation for every track` : ""} (keys work outside this chat box)`;

export interface AcceptOrRejectProps extends Pick<ProposalAnswers, "onAccept" | "onReject"> {
  stillWriting: boolean;
  statusId: string;
}

export function AcceptOrReject({ stillWriting, statusId, onAccept, onReject }: AcceptOrRejectProps) {
  return (
    <div className="proposal-actions">
      <button type="button" className="primary" onClick={onAccept} disabled={stillWriting} aria-describedby={stillWriting ? statusId : undefined}>
        Accept
      </button>
      <button type="button" onClick={onReject}>
        Reject
      </button>
    </div>
  );
}

export function NotApplied({ reason }: { reason: string }) {
  return (
    <p role="alert" className="small">
      Could not be applied: {reason}
    </p>
  );
}
