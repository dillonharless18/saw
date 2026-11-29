import type { ProposalView, SavedChatEntry } from "../bridge";

export type Speaker = SavedChatEntry["from"];

export interface SettingsChange {
  step: number;
  changes: string[];
}

export interface ProposalLink {
  id: number;
}

export interface AcceptedProposal {
  id: number;
  variation: string | null;
  added: number;
}

export interface Cards {
  proposal?: ProposalLink;
  settings?: SettingsChange[];
}

export interface Entry extends Cards {
  id: number;
  from: Speaker;
  text: string;
}

export interface UnclaimedCards {
  written: ProposalLink | null;
  applied: SettingsChange[];
}

export function claimCards(
  from: Speaker,
  unclaimed: UnclaimedCards,
  carded: ReadonlySet<number>,
): { cards: Cards; left: UnclaimedCards } {
  if (from === "user") return { cards: { proposal: undefined, settings: undefined }, left: unclaimed };
  const { written, applied } = unclaimed;
  const proposal = written && !carded.has(written.id) ? written : undefined;
  const settings = applied.length === 0 ? undefined : applied;
  return { cards: { proposal, settings }, left: { written: null, applied: settings ? [] : applied } };
}

export const acceptanceOf = (id: number, accepted: readonly AcceptedProposal[]): AcceptedProposal | undefined =>
  accepted.find((a) => a.id === id);

export function savedEntry(entry: Entry, accepted: readonly AcceptedProposal[], doneSteps: readonly number[]): SavedChatEntry {
  const saved: SavedChatEntry = { from: entry.from, text: entry.text };
  if (entry.proposal) {
    const accepting = acceptanceOf(entry.proposal.id, accepted);
    saved.proposal = accepting
      ? { outcome: "accepted", variation: accepting.variation, added: accepting.added }
      : { outcome: "discarded" };
  }
  if (entry.settings) {
    saved.settings = entry.settings.map(({ step, changes }) => ({ changes, undone: !doneSteps.includes(step) }));
  }
  return saved;
}

export type Standing = "latest" | "buried" | "undone" | "gone";

export function standingOf(step: number, doneSteps: readonly number[], redoStep: number | null): Standing {
  if (doneSteps.at(-1) === step) return "latest";
  if (doneSteps.includes(step)) return "buried";
  return redoStep === step ? "undone" : "gone";
}

export const inEffect = (standing: Standing) => standing === "latest" || standing === "buried";

export type ProposalCardState = "open" | "accepted" | "discarded";

export function proposalCardState(open: ProposalView | null, accepted: object | undefined): ProposalCardState {
  if (open) return "open";
  return accepted ? "accepted" : "discarded";
}

export function hasNoCard(proposal: ProposalView, entries: readonly Entry[]): boolean {
  return !entries.some((entry) => entry.proposal?.id === proposal.id);
}

export function writtenButNotCarded(proposal: ProposalView, written: ProposalLink | null, carded: ReadonlySet<number>): boolean {
  return written?.id === proposal.id && !carded.has(proposal.id);
}

export type WhenToWrite = "onceLoaded" | "notNow" | "now";

export function whenToWrite(loaded: boolean, unreadable: boolean, conversationLength: number): WhenToWrite {
  if (!loaded) return "onceLoaded";
  return unreadable && conversationLength === 0 ? "notNow" : "now";
}
