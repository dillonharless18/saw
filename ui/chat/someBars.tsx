import { useId } from "react";

import type { ProjectView, ProposalView, Tick } from "../bridge";

export type BarSpan = readonly [first: number, last: number];

export interface BarsChoice {
  cycle: BarSpan;
  lengthBars: number;
  ticksPerBar: number;
}

interface TickSpan {
  startTick: Tick;
  endTick: Tick;
}

export const barSpanOf = ({ startTick, endTick }: TickSpan, ticksPerBar: number): BarSpan => [
  Math.floor(startTick / ticksPerBar) + 1,
  Math.max(Math.floor(startTick / ticksPerBar) + 1, Math.ceil(endTick / ticksPerBar)),
];

export const barsChoiceOf = (whole: Pick<ProjectView, "cycleRange" | "lengthBars" | "ticksPerBar"> | null | undefined): BarsChoice | null =>
  whole ? { cycle: barSpanOf(whole.cycleRange, whole.ticksPerBar), lengthBars: whole.lengthBars, ticksPerBar: whole.ticksPerBar } : null;

export const barsInWords = ([first, last]: BarSpan) => (first === last ? `Bar ${first}` : `Bars ${first}–${last}`);

const spoken = ([first, last]: BarSpan) => (first === last ? `bar ${first}` : `bars ${first} to ${last}`);

export function reachOf(open: ProposalView, ticksPerBar: number): BarSpan | null {
  if (open.parts.length === 0) return null;
  const first = Math.min(...open.parts.map((part) => barSpanOf(part.range, ticksPerBar)[0]));
  const last = Math.max(...open.parts.map((part) => barSpanOf(part.range, ticksPerBar)[1]));
  return [first, last];
}

export function barsOnOffer(open: ProposalView, { cycle, ticksPerBar }: BarsChoice): BarSpan | null {
  const reach = reachOf(open, ticksPerBar);
  if (!reach || reach[0] === reach[1]) return null;
  const first = Math.max(cycle[0], reach[0]);
  const last = Math.min(cycle[1], reach[1]);
  if (first > last) return [reach[0], reach[0]];
  if (first === reach[0] && last === reach[1]) return [reach[0], reach[0]];
  return [first, last];
}

export const barsMarked = (open: ProposalView, ticksPerBar: number): BarSpan | null => (open.onlyBars ? barSpanOf(open.onlyBars, ticksPerBar) : null);

export function acceptWords(open: ProposalView, choice: BarsChoice | null): string {
  const marked = choice && barsMarked(open, choice.ticksPerBar);
  return marked ? `Accept ${barsInWords(marked)}` : "Accept";
}

const BY_START = "A note goes with the bar it starts in.";

const offeredWhy = (offered: BarSpan) => `Hear and accept only ${spoken(offered)}. The bars offered are the cycle's, where it lies over the proposal. ${BY_START}`;

interface SomeBarsProps {
  open: ProposalView;
  choice: BarsChoice;
  onOnlyBars(bars: BarSpan | null): void;
}

function BarField({ label, value, min, max, onValue }: { label: string; value: number; min: number; max: number; onValue(bar: number): void }) {
  return (
    <input
      type="number"
      className="proposal-bar-field"
      aria-label={label}
      value={value}
      min={min}
      max={max}
      onChange={(event) => {
        const bar = Number(event.currentTarget.value);
        if (Number.isInteger(bar) && bar >= min && bar <= max) onValue(bar);
      }}
    />
  );
}

function Marked({ marked, choice, onOnlyBars }: { marked: BarSpan; choice: BarsChoice; onOnlyBars: SomeBarsProps["onOnlyBars"] }) {
  const [first, last] = marked;
  const describedBy = useId();
  return (
    <div className="proposal-some-bars is-marked" role="group" aria-label="Bars to accept" aria-describedby={describedBy}>
      <span>Only bars</span>
      <BarField label="First bar" value={first} min={1} max={choice.lengthBars} onValue={(bar) => onOnlyBars([bar, Math.max(bar, last)])} />
      <span>to</span>
      <BarField label="Last bar" value={last} min={1} max={choice.lengthBars} onValue={(bar) => onOnlyBars([Math.min(first, bar), bar])} />
      <button type="button" onClick={() => onOnlyBars(null)}>
        Every Bar
      </button>
      <span id={describedBy} className="muted small">
        You hear only these bars changed. {BY_START}
      </span>
    </div>
  );
}

function Accepted({ open, ticksPerBar }: { open: ProposalView; ticksPerBar: number }) {
  const accepted = open.barsAccepted ?? [];
  if (accepted.length === 0) return null;
  const taken = accepted.map((range) => barsInWords(barSpanOf(range, ticksPerBar)));
  return <p className="small proposal-bars-accepted" role="status">{`${taken.join(", ")} accepted · the rest stays open`}</p>;
}

export function SomeBars({ open, choice, onOnlyBars }: SomeBarsProps) {
  const marked = barsMarked(open, choice.ticksPerBar);
  const offered = marked ? null : barsOnOffer(open, choice);
  return (
    <>
      <Accepted open={open} ticksPerBar={choice.ticksPerBar} />
      {marked && <Marked marked={marked} choice={choice} onOnlyBars={onOnlyBars} />}
      {offered && (
        <div className="proposal-some-bars">
          <button type="button" onClick={() => onOnlyBars(offered)} title={offeredWhy(offered)} aria-description={offeredWhy(offered)}>
            {`Only ${barsInWords(offered)}`}
          </button>
        </div>
      )}
    </>
  );
}
