import { useId } from "react";

import type { Hearing, ProposalView, SetAsideView } from "../bridge";
import {
  keptTotals,
  keptTracks,
  NOT_KEPT,
  proposalCardState,
  whySetAsideInWords,
  type AcceptedCard,
  type ClosedCard,
} from "./entries";
import { UndoneNote } from "./UndoneNote";

export const plural = (count: number) => `${count} ${count === 1 ? "note" : "notes"}`;

export interface ProposalAnswers {
  onAccept(): void;
  onReject(): void;
  onHear(side: Hearing): void;
  onSelect(index: number): void;
}

export const nothing = () => {};

export const NO_ANSWERS: ProposalAnswers = { onAccept: nothing, onReject: nothing, onHear: nothing, onSelect: nothing };

interface ProposalCardProps extends ProposalAnswers {
  open: ProposalView | null;
  accepted: AcceptedCard | undefined;
  closed?: ClosedCard;
  onBringBack?(): void;
  past?: boolean;
}

const SIDES: { side: Hearing; label: string }[] = [
  { side: "original", label: "Original" },
  { side: "proposal", label: "Proposal" },
];

export function tabText(index: number, label: string): string {
  const key = String(index + 1);
  return label === key ? key : `${key} ${label}`;
}

export const onTracks = (parts: number) => (parts > 1 ? `, on ${parts} tracks` : "");

function OpenSummary({ open }: { open: ProposalView }) {
  const chosen = open.variations[open.selected];
  return (
    <p>
      <strong>Proposed change:</strong> {plural(chosen.added)} in place of {chosen.removed}
      {onTracks(open.parts.length)}.
    </p>
  );
}

function NotApplied({ reason }: { reason: string }) {
  return (
    <p role="alert" className="small">
      Could not be applied: {reason}
    </p>
  );
}

function VariationTabs({ open, onSelect }: { open: ProposalView; onSelect(index: number): void }) {
  return (
    <div className="proposal-tabs" role="tablist" aria-label="Variations">
      {open.variations.map((variation, index) => (
        <button
          key={variation.label}
          type="button"
          role="tab"
          aria-selected={index === open.selected}
          className={index === open.selected ? "is-chosen" : undefined}
          onClick={() => onSelect(index)}
        >
          {tabText(index, variation.label)}
        </button>
      ))}
    </div>
  );
}

function HearingSwitch({ hearing, onHear }: { hearing: Hearing; onHear(side: Hearing): void }) {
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

function OpenAnswers({ open, onAccept, onReject, onHear, onSelect }: { open: ProposalView } & ProposalAnswers) {
  const variations = open.variations.length;
  return (
    <>
      {variations > 1 && <VariationTabs open={open} onSelect={onSelect} />}
      <HearingSwitch hearing={open.hearing} onHear={onHear} />
      <div className="proposal-actions">
        <button type="button" className="primary" onClick={onAccept}>
          Accept
        </button>
        <button type="button" onClick={onReject}>
          Reject
        </button>
      </div>
      <p className="muted small">
        Enter accepts · Esc rejects · A switches what plays
        {variations > 1 && ` · 1–${variations} pick a variation`} (keys work outside this chat box)
      </p>
    </>
  );
}

function chosenInWords(kept: SetAsideView): string {
  const chosen = kept.variations[kept.selected];
  if (!chosen || kept.variations.length < 2) return "";
  return `variation “${chosen.label}” of ${kept.variations.length}, `;
}

function KeptSummary({ kept }: { kept: SetAsideView }) {
  const tracks = keptTracks(kept);
  const { added, removed } = keptTotals(tracks);
  return (
    <>
      <p>
        <strong>Proposed change:</strong> {chosenInWords(kept)}
        {plural(added)} in place of {removed}
        {onTracks(tracks.length)}.
      </p>
      <ul className="proposal-tracks" aria-label="Tracks">
        {tracks.map((row, place) => (
          <li key={place}>
            {row.name}: {plural(row.added)} in place of {row.removed}
          </li>
        ))}
      </ul>
    </>
  );
}

function KeptAnswers({ kept, onBringBack }: { kept: SetAsideView; onBringBack(): void }) {
  const reasonId = useId();
  const cantBringBack = kept.cantBringBack;
  return (
    <>
      <div className="proposal-actions">
        <span className="muted small">{whySetAsideInWords(kept.why)}</span>
        <button
          type="button"
          onClick={onBringBack}
          disabled={cantBringBack !== null}
          aria-describedby={cantBringBack === null ? undefined : reasonId}
        >
          Bring back
        </button>
      </div>
      {cantBringBack !== null && (
        <p id={reasonId} className="muted small">
          {cantBringBack}
        </p>
      )}
    </>
  );
}

function AcceptedNote({ accepted, past }: { accepted: AcceptedCard; past: boolean }) {
  return (
    <p className="muted small">
      Accepted{accepted.variation !== null && ` variation “${accepted.variation}”`}: {plural(accepted.added)} written
      {!past && " · ⌘Z undoes it"}
    </p>
  );
}

export function ProposalCard({ open, accepted, closed = NOT_KEPT, onBringBack = nothing, past = false, ...answers }: ProposalCardProps) {
  const state = proposalCardState(open, accepted, closed);
  const kept = state === "setAside" ? closed.kept : undefined;
  return (
    <div role="group" aria-label="Proposed change" className={`proposal-card is-${state}`}>
      {open && (
        <>
          <OpenSummary open={open} />
          {open.notApplied !== null && <NotApplied reason={open.notApplied} />}
          <OpenAnswers open={open} {...answers} />
        </>
      )}
      {kept && (
        <>
          <KeptSummary kept={kept} />
          <KeptAnswers kept={kept} onBringBack={onBringBack} />
        </>
      )}
      {!open && !kept && (
        <p>
          <strong>Proposed change</strong>
        </p>
      )}
      {state === "accepted" && accepted && <AcceptedNote accepted={accepted} past={past} />}
      {state === "undone" && accepted && <UndoneNote standing={accepted.standing} />}
      {state === "broughtBack" && <p className="muted small">Brought back below</p>}
      {state === "discarded" && <p className="muted small">Discarded</p>}
    </div>
  );
}
