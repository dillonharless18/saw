import type { ProposalView, ProposedNote } from "../bridge";
import { highest, lowest } from "./extent";
import type { View } from "./view";

export interface ProposedFrame {
  id: number;
  range: View;
}

const NOTHING_PROPOSED: readonly ProposedNote[] = [];

export const proposedNotesOf = (proposal: ProposalView | null): readonly ProposedNote[] => proposal?.parts[0]?.added ?? NOTHING_PROPOSED;

function spanOfNotes(notes: readonly ProposedNote[]): View {
  return {
    startTick: lowest(notes.map((note) => note.startTick)),
    endTick: highest(notes.map((note) => note.startTick + note.durationTicks)),
  };
}

export function proposalFrame(proposal: ProposalView | null): ProposedFrame | null {
  const part = proposal?.parts[0];
  if (!proposal || !part) return null;
  const range = part.added.length > 0 ? spanOfNotes(part.added) : part.range;
  return { id: proposal.id, range };
}
