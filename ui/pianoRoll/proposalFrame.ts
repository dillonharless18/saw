import type { ProposalPart, ProposalView, ProposedNote } from "../bridge";
import { highest, lowest } from "./extent";
import type { TickRange } from "./geometry";
import type { FrameOnce } from "./timelineFrame";

const NOTHING_PROPOSED: readonly ProposedNote[] = [];
const NO_CLIPS_PROPOSED: readonly TickRange[] = [];

export const showingPart = (proposal: ProposalView | null): ProposalPart | undefined => proposal?.parts[0];

export const proposedNotesOf = (proposal: ProposalView | null): readonly ProposedNote[] => showingPart(proposal)?.added ?? NOTHING_PROPOSED;

export const proposedClipsOf = (proposal: ProposalView | null): readonly TickRange[] => showingPart(proposal)?.clips ?? NO_CLIPS_PROPOSED;

function spanOfNotes(notes: readonly ProposedNote[]): TickRange {
  return {
    startTick: lowest(notes.map((note) => note.startTick)),
    endTick: highest(notes.map((note) => note.startTick + note.durationTicks)),
  };
}

function barsOfPart(part: ProposalPart): TickRange {
  if (part.added.length === 0) return part.range;
  const notes = spanOfNotes(part.added);
  return { startTick: Math.min(part.range.startTick, notes.startTick), endTick: Math.max(part.range.endTick, notes.endTick) };
}

const isEmpty = (range: TickRange) => range.endTick <= range.startTick;

export function outsideTheProposal(proposal: ProposalView | null, lengthTicks: number): TickRange[] {
  const part = showingPart(proposal);
  if (!part) return [];
  const bars = barsOfPart(part);
  const before = { startTick: 0, endTick: bars.startTick };
  const after = { startTick: bars.endTick, endTick: Math.max(lengthTicks, bars.endTick) };
  return [before, after].filter((range) => !isEmpty(range));
}

export function proposalFrame(proposal: ProposalView | null): FrameOnce | null {
  const part = showingPart(proposal);
  if (!proposal || !part) return null;
  const range = part.added.length > 0 ? spanOfNotes(part.added) : part.range;
  return { id: proposal.id, range };
}
