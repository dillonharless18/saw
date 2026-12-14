import { useId, useState, type ReactNode } from "react";

import type { Hearing, KindCount, KindOfChangeView, PickRow, ProposalView, SetAsideView, TrackId, TrackRow, VariationView } from "../bridge";
import {
  keptTracks,
  kindsChanged,
  NOT_KEPT,
  notesChanged,
  proposalCardState,
  whySetAsideInWords,
  type AcceptedCard,
  type ClosedCard,
  type ProposalCardState,
} from "./entries";
import { UndoneNote } from "./UndoneNote";

export const plural = (count: number) => `${count} ${count === 1 ? "note" : "notes"}`;

export interface ProposalAnswers {
  onAccept(): void;
  onReject(): void;
  onHear(side: Hearing): void;
  onPick(trackId: TrackId | null, index: number): void;
}

export const nothing = () => {};

export const NO_ANSWERS: ProposalAnswers = { onAccept: nothing, onReject: nothing, onHear: nothing, onPick: nothing };

interface ProposalCardProps extends ProposalAnswers {
  kinds: readonly KindOfChangeView[];
  open: ProposalView | null;
  accepted: AcceptedCard | undefined;
  closed?: ClosedCard;
  onBringBack?(): void;
  past?: boolean;
  stillWriting?: boolean;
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

export const wordingOf = (kinds: readonly KindOfChangeView[], kind: string) => kinds.find((each) => each.kind === kind)?.wording ?? kind;

export const kindsInWords = (kinds: readonly KindOfChangeView[], counts: readonly KindCount[]) =>
  counts.map((count) => `${count.notes} ${wordingOf(kinds, count.kind)}`).join(", ");

const rowInWords = (kinds: readonly KindOfChangeView[], row: TrackRow) =>
  row.notes === 0 ? `${row.name}: unchanged` : `${row.name}: ${plural(row.notes)} · ${kindsInWords(kinds, row.kinds)}`;

const tracksChanged = (tracks: readonly TrackRow[]) => tracks.filter((row) => row.notes > 0).length;

function Total({ tracks, lead = "" }: { tracks: readonly TrackRow[]; lead?: string }) {
  return (
    <p>
      <strong>Proposed change:</strong> {lead}
      {plural(notesChanged(tracks))} changed{onTracks(tracksChanged(tracks))}.
    </p>
  );
}

function TrackList({ count, children }: { count: number; children: ReactNode }) {
  return count > 0 ? (
    <ul className="proposal-tracks" aria-label="Tracks">
      {children}
    </ul>
  ) : null;
}

function RowSummary({ summary }: { summary: string }) {
  const [opened, setOpened] = useState(false);
  return (
    <button
      type="button"
      className={`proposal-row-summary${opened ? " is-opened" : ""}`}
      aria-expanded={opened}
      onClick={() => setOpened(!opened)}
    >
      <span className="proposal-row-summary-text">{summary}</span>
    </button>
  );
}

function TrackRowItem({ row, kinds, children }: { row: TrackRow; kinds: readonly KindOfChangeView[]; children?: ReactNode }) {
  return (
    <li>
      <span className="proposal-row-counts">{rowInWords(kinds, row)}</span>
      {children}
      {row.summary && <RowSummary summary={row.summary} />}
    </li>
  );
}

function ChangeSummary({ tracks, kinds, lead = "" }: { tracks: readonly TrackRow[]; kinds: readonly KindOfChangeView[]; lead?: string }) {
  return (
    <>
      <Total tracks={tracks} lead={lead} />
      <TrackList count={tracks.length}>
        {tracks.map((row, place) => (
          <TrackRowItem key={place} row={row} kinds={kinds} />
        ))}
      </TrackList>
    </>
  );
}

function RowPicks({ row, variations, onPick }: { row: PickRow; variations: readonly VariationView[]; onPick: ProposalAnswers["onPick"] }) {
  return (
    <span className="proposal-row-picks" role="group" aria-label={`Variation for ${row.name}`}>
      {variations.map((variation, index) => (
        <button
          key={variation.label}
          type="button"
          aria-pressed={index === row.picked}
          className={index === row.picked ? "is-chosen" : undefined}
          onClick={() => onPick(row.trackId, index)}
        >
          {tabText(index, variation.label)}
        </button>
      ))}
    </span>
  );
}

function PickedSummary({ open, kinds, onPick }: { open: ProposalView; kinds: readonly KindOfChangeView[]; onPick: ProposalAnswers["onPick"] }) {
  const offered = open.variations.length > 1;
  return (
    <>
      <Total tracks={open.tracks} />
      <TrackList count={open.tracks.length}>
        {open.tracks.map((row) => (
          <TrackRowItem key={row.trackId} row={row} kinds={kinds}>
            {offered && <RowPicks row={row} variations={open.variations} onPick={onPick} />}
          </TrackRowItem>
        ))}
      </TrackList>
    </>
  );
}

function NotApplied({ reason }: { reason: string }) {
  return (
    <p role="alert" className="small">
      Could not be applied: {reason}
    </p>
  );
}

function VariationTabs({ open, onPick }: { open: ProposalView; onPick: ProposalAnswers["onPick"] }) {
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

const STILL_WRITING = "Claude is still writing…";

const shortcutsInWords = (variations: number, stillWriting: boolean) =>
  `${stillWriting ? "" : "Enter accepts · "}Esc rejects · A switches what plays${variations > 1 ? ` · 1–${variations} pick a variation for every track` : ""} (keys work outside this chat box)`;

function AcceptOrReject({ stillWriting, onAccept, onReject }: { stillWriting: boolean } & Pick<ProposalAnswers, "onAccept" | "onReject">) {
  const hintId = useId();
  return (
    <div className="proposal-actions">
      <button type="button" className="primary" onClick={onAccept} disabled={stillWriting} aria-describedby={stillWriting ? hintId : undefined}>
        Accept
      </button>
      <button type="button" onClick={onReject}>
        Reject
      </button>
      {stillWriting && (
        <span id={hintId} className="muted small">
          {STILL_WRITING}
        </span>
      )}
    </div>
  );
}

function OpenAnswers({ open, stillWriting, onAccept, onReject, onHear, onPick }: { open: ProposalView; stillWriting: boolean } & ProposalAnswers) {
  const variations = open.variations.length;
  return (
    <>
      {variations > 1 && <VariationTabs open={open} onPick={onPick} />}
      <HearingSwitch hearing={open.hearing} onHear={onHear} />
      <AcceptOrReject stillWriting={stillWriting} onAccept={onAccept} onReject={onReject} />
      <p className="muted small">{shortcutsInWords(variations, stillWriting)}</p>
    </>
  );
}

function chosenInWords(kept: SetAsideView): string {
  if (kept.variations.length < 2) return "";
  const chosen = kept.pickedForAll === null ? undefined : kept.variations[kept.pickedForAll];
  if (!chosen) return `variations picked by track from ${kept.variations.length}, `;
  return `variation “${chosen.label}” of ${kept.variations.length}, `;
}

function KeptAnswers({ kept, onBringBack }: { kept: SetAsideView; onBringBack(): void }) {
  const reasonId = useId();
  const reason = kept.cantBringBack;
  const refused = reason !== null;
  return (
    <>
      <div className="proposal-actions">
        <span className="muted small">{whySetAsideInWords(kept.why)}</span>
        <button type="button" onClick={onBringBack} disabled={refused} aria-describedby={refused ? reasonId : undefined}>
          Bring back
        </button>
      </div>
      {refused && (
        <p id={reasonId} className="muted small">
          {reason}
        </p>
      )}
    </>
  );
}

function writtenInWords(kinds: readonly KindOfChangeView[], accepted: AcceptedCard): string {
  const changed = kindsChanged(accepted.tracks ?? []);
  return changed.length > 0 ? kindsInWords(kinds, changed) : `${plural(accepted.added)} written`;
}

function AcceptedNote({ kinds, accepted, past }: { kinds: readonly KindOfChangeView[]; accepted: AcceptedCard; past: boolean }) {
  return (
    <p className="muted small">
      Accepted{accepted.variation !== null && ` variation “${accepted.variation}”`}: {writtenInWords(kinds, accepted)}
      {!past && " · ⌘Z undoes it"}
    </p>
  );
}

function ClosedSummary({ tracks, kinds }: { tracks: readonly TrackRow[] | undefined; kinds: readonly KindOfChangeView[] }) {
  if (tracks) return <ChangeSummary tracks={tracks} kinds={kinds} />;
  return (
    <p>
      <strong>Proposed change</strong>
    </p>
  );
}

interface WhatWasProposedProps {
  kinds: readonly KindOfChangeView[];
  open: ProposalView | null;
  kept: SetAsideView | undefined;
  seen: readonly TrackRow[] | undefined;
  stillWriting: boolean;
  onBringBack(): void;
  answers: ProposalAnswers;
}

function WhatWasProposed({ kinds, open, kept, seen, stillWriting, onBringBack, answers }: WhatWasProposedProps) {
  if (open)
    return (
      <>
        <PickedSummary open={open} kinds={kinds} onPick={answers.onPick} />
        {open.notApplied !== null && <NotApplied reason={open.notApplied} />}
        <OpenAnswers open={open} stillWriting={stillWriting} {...answers} />
      </>
    );
  if (kept)
    return (
      <>
        <ChangeSummary tracks={keptTracks(kept)} kinds={kinds} lead={chosenInWords(kept)} />
        <KeptAnswers kept={kept} onBringBack={onBringBack} />
      </>
    );
  return <ClosedSummary tracks={seen} kinds={kinds} />;
}

interface WhatBecameOfItProps {
  kinds: readonly KindOfChangeView[];
  state: ProposalCardState;
  accepted: AcceptedCard | undefined;
  past: boolean;
}

function WhatBecameOfIt({ kinds, state, accepted, past }: WhatBecameOfItProps) {
  if (state === "accepted" && accepted) return <AcceptedNote kinds={kinds} accepted={accepted} past={past} />;
  if (state === "undone" && accepted) return <UndoneNote standing={accepted.standing} />;
  if (state === "broughtBack") return <p className="muted small">Brought back below</p>;
  if (state === "discarded") return <p className="muted small">Discarded</p>;
  return null;
}

export function ProposalCard({
  kinds,
  open,
  accepted,
  closed = NOT_KEPT,
  onBringBack = nothing,
  past = false,
  stillWriting = false,
  ...answers
}: ProposalCardProps) {
  const state = proposalCardState(open, accepted, closed);
  const kept = state === "setAside" ? closed.kept : undefined;
  const seen = accepted ? accepted.tracks : closed.seen;
  return (
    <div role="group" aria-label="Proposed change" className={`proposal-card is-${state}`}>
      <WhatWasProposed kinds={kinds} open={open} kept={kept} seen={seen} stillWriting={stillWriting} onBringBack={onBringBack} answers={answers} />
      <WhatBecameOfIt kinds={kinds} state={state} accepted={accepted} past={past} />
    </div>
  );
}
