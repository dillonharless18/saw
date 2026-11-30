import type { PastProposal, PastSettingsChange, ProposalView, SavedChatEntry } from "../bridge";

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
  step: number | null;
}

export interface AcceptedCard {
  variation: string | null;
  added: number;
  standing: Standing;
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

export function savedEntry(entry: Entry, accepted: readonly AcceptedProposal[], doneSteps: readonly number[]): SavedChatEntry {
  const saved: SavedChatEntry = { from: entry.from, text: entry.text };
  if (entry.proposal) saved.proposal = savedProposal(entry.proposal, accepted, doneSteps);
  if (entry.settings) {
    saved.settings = entry.settings.map(({ step, changes }) => ({ changes, undone: isUndone(step, doneSteps) }));
  }
  return saved;
}

function savedProposal(link: ProposalLink, accepted: readonly AcceptedProposal[], doneSteps: readonly number[]): PastProposal {
  const accepting = acceptanceOf(link.id, accepted);
  if (!accepting) return { outcome: "discarded" };
  return {
    outcome: "accepted",
    variation: accepting.variation,
    added: accepting.added,
    undone: acceptanceUndone(accepting.step, doneSteps),
  };
}

const isUndone = (step: number, doneSteps: readonly number[]) => !doneSteps.includes(step);

export type Standing = "latest" | "buried" | "undone" | "gone";

export function standingOf(step: number, doneSteps: readonly number[], redoStep: number | null): Standing {
  if (doneSteps.at(-1) === step) return "latest";
  if (doneSteps.includes(step)) return "buried";
  return redoStep === step ? "undone" : "gone";
}

export const acceptanceOf = (id: number, accepted: readonly AcceptedProposal[]): AcceptedProposal | undefined =>
  accepted.find((a) => a.id === id);

export function acceptedStep(newestBefore: number | undefined, doneStepsAfter: readonly number[]): number | null {
  const newestAfter = doneStepsAfter.at(-1);
  return newestAfter === undefined || newestAfter === newestBefore ? null : newestAfter;
}

export const acceptanceUndone = (step: number | null, doneSteps: readonly number[]): boolean =>
  step !== null && isUndone(step, doneSteps);

export const acceptanceStanding = (step: number | null, doneSteps: readonly number[], redoStep: number | null): Standing =>
  step === null ? "buried" : standingOf(step, doneSteps, redoStep);

export function acceptedCardOf(
  id: number,
  accepted: readonly AcceptedProposal[],
  doneSteps: readonly number[],
  redoStep: number | null,
): AcceptedCard | undefined {
  const accepting = acceptanceOf(id, accepted);
  if (!accepting) return undefined;
  const { variation, added, step } = accepting;
  return { variation, added, standing: acceptanceStanding(step, doneSteps, redoStep) };
}

type PastAccepted = Extract<PastProposal, { outcome: "accepted" }>;

export const pastStanding = ({ undone }: PastSettingsChange | PastAccepted): Standing => (undone ? "gone" : "buried");

export const howAccepted = (proposal: PastProposal): AcceptedCard | undefined =>
  proposal.outcome === "accepted"
    ? { variation: proposal.variation, added: proposal.added, standing: pastStanding(proposal) }
    : undefined;

export const inEffect = (standing: Standing) => standing === "latest" || standing === "buried";

export function undoneWords(standing: Standing): string | null {
  if (standing === "undone") return "Undone · ⇧⌘Z brings it back";
  return standing === "gone" ? "Undone" : null;
}

export type ProposalCardState = "open" | "not-applied" | "accepted" | "undone" | "discarded";

export function proposalCardState(open: ProposalView | null, accepted: AcceptedCard | undefined): ProposalCardState {
  if (open) return open.notApplied === null ? "open" : "not-applied";
  if (!accepted) return "discarded";
  return inEffect(accepted.standing) ? "accepted" : "undone";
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
