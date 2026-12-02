import type { ClipView, ProposalPart } from "../bridge";
import { gapsBetween } from "./clipBlocks";
import { overlap, type TickRange } from "./geometry";

const barLineAtOrAfter = (tick: number, ticksPerBar: number) => Math.ceil(tick / ticksPerBar) * ticksPerBar;
const barLineAtOrBefore = (tick: number, ticksPerBar: number) => Math.floor(tick / ticksPerBar) * ticksPerBar;

function wholeBarsWithin({ startTick, endTick }: TickRange, ticksPerBar: number): TickRange | null {
  const whole = { startTick: barLineAtOrAfter(startTick, ticksPerBar), endTick: barLineAtOrBefore(endTick, ticksPerBar) };
  return whole.startTick < whole.endTick ? whole : null;
}

const outToBarLines = ({ startTick, endTick }: TickRange, ticksPerBar: number, lengthTicks: number): TickRange => ({
  startTick: barLineAtOrBefore(startTick, ticksPerBar),
  endTick: Math.min(barLineAtOrAfter(endTick, ticksPerBar), lengthTicks),
});

const writesIn = (part: ProposalPart, gap: TickRange) =>
  part.added.some((note) => note.startTick >= gap.startTick && note.startTick < gap.endTick);

function clipsMadeFor(part: ProposalPart, gaps: readonly TickRange[], ticksPerBar: number, lengthTicks: number): TickRange[] {
  const range = outToBarLines(part.range, ticksPerBar, lengthTicks);
  return gaps
    .flatMap((gap) => {
      const inRange = overlap(gap, range);
      return (inRange && wholeBarsWithin(inRange, ticksPerBar)) ?? [];
    })
    .filter((gap) => writesIn(part, gap));
}

export function proposedClips(
  clips: readonly ClipView[],
  parts: readonly ProposalPart[],
  ticksPerBar: number,
  lengthTicks: number,
): TickRange[] {
  const gaps = gapsBetween(clips, lengthTicks);
  return parts.flatMap((part) => clipsMadeFor(part, gaps, ticksPerBar, lengthTicks));
}
