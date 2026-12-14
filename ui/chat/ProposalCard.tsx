import { useId, useState, type ReactNode } from "react";

import type { Hearing, KindOfChangeView, PickRow, ProposalView, SetAsideView, TrackId, TrackRow, VariationView } from "../bridge";
import {
  keptTracks,
  NOT_KEPT,
  notesChanged,
  proposalCardState,
  type AcceptedCard,
  type ClosedCard,
} from "./entries";
import { chosenInWords, decidedHeadline, kindsInWords, onTracks, openHeadline, plural, tabText, type Headline } from "./cardWords";
import { AcceptOrReject, HearingSwitch, NotApplied, shortcutsInWords, VariationTabs } from "./proposalAnswers";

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
  inRoll?: boolean;
}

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

interface OpenAnswersProps extends ProposalAnswers {
  open: ProposalView;
  stillWriting: boolean;
  statusId: string;
}

function OpenAnswers({ open, stillWriting, statusId, onAccept, onReject, onHear, onPick }: OpenAnswersProps) {
  const variations = open.variations.length;
  return (
    <>
      {variations > 1 && <VariationTabs open={open} onPick={onPick} />}
      <HearingSwitch hearing={open.hearing} onHear={onHear} />
      <AcceptOrReject stillWriting={stillWriting} statusId={statusId} onAccept={onAccept} onReject={onReject} />
      <p className="muted small">{shortcutsInWords(variations, stillWriting)}</p>
    </>
  );
}

function BringBack({ kept, onBringBack }: { kept: SetAsideView; onBringBack(): void }) {
  const reasonId = useId();
  const reason = kept.cantBringBack;
  const refused = reason !== null;
  return (
    <>
      <button type="button" onClick={onBringBack} disabled={refused} aria-describedby={refused ? reasonId : undefined}>
        Bring back
      </button>
      {refused && (
        <p id={reasonId} className="muted small proposal-refused">
          {reason}
        </p>
      )}
    </>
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

function OpenParts({ kinds, open, stillWriting, answers }: { kinds: readonly KindOfChangeView[]; open: ProposalView; stillWriting: boolean; answers: ProposalAnswers }) {
  const statusId = useId();
  return (
    <>
      <p id={statusId} className="proposal-headline" aria-live="polite">
        {openHeadline(stillWriting, open.variations.length, open.notApplied === null)}
      </p>
      <PickedSummary open={open} kinds={kinds} onPick={answers.onPick} />
      {open.notApplied !== null && <NotApplied reason={open.notApplied} />}
      <OpenAnswers open={open} stillWriting={stillWriting} statusId={statusId} {...answers} />
    </>
  );
}

export const OPEN_IN_ROLL = "Proposal open in the piano roll";

function InRollParts({ kinds, open, stillWriting, onPick }: { kinds: readonly KindOfChangeView[]; open: ProposalView; stillWriting: boolean; onPick: ProposalAnswers["onPick"] }) {
  const [folded, setFolded] = useState(true);
  const detailsId = useId();
  return (
    <>
      <div className="proposal-headline">
        <Fold headline={{ mark: "", words: OPEN_IN_ROLL }} folded={folded} detailsId={detailsId} onToggle={() => setFolded(!folded)} />
      </div>
      <div id={detailsId} className="proposal-details" hidden={folded}>
        {!folded && (
          <>
            <PickedSummary open={open} kinds={kinds} onPick={onPick} />
            <p className="muted small">{shortcutsInWords(open.variations.length, stillWriting)}</p>
          </>
        )}
      </div>
    </>
  );
}

interface OpenCardProps {
  kinds: readonly KindOfChangeView[];
  open: ProposalView;
  stillWriting: boolean;
  answers: ProposalAnswers;
  inRoll: boolean;
}

function OpenCard({ kinds, open, stillWriting, answers, inRoll }: OpenCardProps) {
  if (inRoll) return <InRollParts kinds={kinds} open={open} stillWriting={stillWriting} onPick={answers.onPick} />;
  return <OpenParts kinds={kinds} open={open} stillWriting={stillWriting} answers={answers} />;
}

function Fold({ headline, folded, detailsId, onToggle }: { headline: Headline; folded: boolean; detailsId: string; onToggle(): void }) {
  return (
    <button type="button" className="proposal-fold" aria-expanded={!folded} aria-controls={detailsId} onClick={onToggle}>
      {headline.mark && (
        <span className="proposal-mark" aria-hidden="true">
          {headline.mark}
        </span>
      )}
      <span className="proposal-headline-words">{headline.words}</span>
    </button>
  );
}

interface DecidedDetailsProps {
  kinds: readonly KindOfChangeView[];
  kept: SetAsideView | undefined;
  seen: readonly TrackRow[] | undefined;
}

function DecidedDetails({ kinds, kept, seen }: DecidedDetailsProps) {
  if (kept) return <ChangeSummary tracks={keptTracks(kept)} kinds={kinds} lead={chosenInWords(kept)} />;
  return <ClosedSummary tracks={seen} kinds={kinds} />;
}

interface DecidedPartsProps extends DecidedDetailsProps {
  headline: Headline;
  undoable: boolean;
  onBringBack(): void;
}

function DecidedParts({ headline, undoable, onBringBack, ...details }: DecidedPartsProps) {
  const [folded, setFolded] = useState(true);
  const detailsId = useId();
  return (
    <>
      <div className="proposal-headline">
        <Fold headline={headline} folded={folded} detailsId={detailsId} onToggle={() => setFolded(!folded)} />
        {undoable && <span className="muted small">⌘Z undoes it</span>}
        {details.kept && <BringBack kept={details.kept} onBringBack={onBringBack} />}
      </div>
      <div id={detailsId} className="proposal-details" hidden={folded}>
        {!folded && <DecidedDetails {...details} />}
      </div>
    </>
  );
}

export function ProposalCard({
  kinds,
  open,
  accepted,
  closed = NOT_KEPT,
  onBringBack = nothing,
  past = false,
  stillWriting = false,
  inRoll = false,
  ...answers
}: ProposalCardProps) {
  const state = proposalCardState(open, accepted, closed);
  const kept = state === "setAside" ? closed.kept : undefined;
  const seen = accepted ? accepted.tracks : closed.seen;
  const headline = decidedHeadline(kinds, state, accepted, kept) ?? { mark: "", words: "Proposed change" };
  return (
    <div role="group" aria-label="Proposed change" className={`proposal-card is-${state}${open && stillWriting ? " is-writing" : ""}`}>
      {open ? (
        <OpenCard kinds={kinds} open={open} stillWriting={stillWriting} answers={answers} inRoll={inRoll} />
      ) : (
        <DecidedParts kinds={kinds} headline={headline} kept={kept} seen={seen} undoable={state === "accepted" && !past} onBringBack={onBringBack} />
      )}
    </div>
  );
}
