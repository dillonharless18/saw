import type { ProposalPart, ProposalView, ProposedNote } from "../bridge";
import { highest, lowest } from "./extent";
import type { TickRange } from "./geometry";
import type { FrameOnce } from "./timelineFrame";

const NOTHING_PROPOSED: readonly ProposedNote[] = [];

export const showingPart = (proposal: ProposalView | null): ProposalPart | undefined => proposal?.parts[0];

export const proposedNotesOf = (proposal: ProposalView | null): readonly ProposedNote[] => showingPart(proposal)?.added ?? NOTHING_PROPOSED;

function spanOfNotes(notes: readonly ProposedNote[]): TickRange {
  return {
    startTick: lowest(notes.map((note) => note.startTick)),
    endTick: highest(notes.map((note) => note.startTick + note.durationTicks)),
  };
}

export function proposalFrame(proposal: ProposalView | null): FrameOnce | null {
  const part = showingPart(proposal);
  if (!proposal || !part) return null;
  const range = part.added.length > 0 ? spanOfNotes(part.added) : part.range;
  return { id: proposal.id, range };
}
