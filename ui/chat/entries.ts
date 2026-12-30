import type { KindCount, OutsideWork, PastProposal, PastSettingsChange, PickRow, ProposalView, SavedChatEntry, SetAsideView, TrackExported, TrackId, TrackRow, WhySetAside } from "../bridge";
import { asLeftWhenTheReplyEnded, type Checklist } from "../model/checklist";
import { lineOfferSaved, type LineOffer } from "../model/lineOffers";
import type { Picture } from "../model/provider";
import { answersSaved, type QuestionCard } from "../model/questions";
import type { MessagePart } from "./quotes";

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
  tracks: readonly TrackRow[];
  leftOut?: readonly string[];
}

export interface AcceptedCard {
  variation: string | null;
  added: number;
  standing: Standing;
  tracks: readonly TrackRow[] | undefined;
  leftOut?: readonly string[];
}

export interface Cards {
  proposal?: ProposalLink;
  settings?: SettingsChange[];
  lyrics?: number[];
  lineOffers?: LineOffer[];
  questions?: QuestionCard[];
  lookedAt?: Picture[];
  remembered?: number[];
  coloursCards?: number[];
  checklist?: Checklist;
  exported?: TrackExported[];
}

export interface Entry extends Cards {
  id: number;
  from: Speaker;
  text: string;
  offersCarryOn?: boolean;
  steps?: readonly string[];
  app?: string;
  parts?: readonly MessagePart[];
  pictures?: readonly Picture[];
}

export interface UnclaimedCards {
  proposal: ProposalLink | null;
  settings: SettingsChange[];
  lyrics: number[];
  lineOffers: LineOffer[];
  questions: readonly QuestionCard[];
  lookedAt: Picture[];
  remembered: number[];
  coloursCards: number[];
  checklist: Checklist | null;
  exported: TrackExported[];
}

export type HeldCards = Omit<UnclaimedCards, "questions">;

export const NOTHING_HELD: HeldCards = { proposal: null, settings: [], lyrics: [], lineOffers: [], lookedAt: [], remembered: [], coloursCards: [], checklist: null, exported: [] };

export const NOTHING_UNCLAIMED: UnclaimedCards = { ...NOTHING_HELD, questions: [] };

export const proposalCarriedOn = (carriesOn: boolean, open: ProposalView | null): ProposalLink | null =>
  carriesOn && open ? { id: open.id } : null;

export function savedEntry(entry: Entry, accepted: readonly AcceptedProposal[], doneSteps: readonly number[]): SavedChatEntry {
  const saved: SavedChatEntry = { from: entry.from, text: entry.text };
  if (entry.proposal) saved.proposal = savedProposal(entry.proposal, accepted, doneSteps);
  if (entry.settings) {
    saved.settings = entry.settings.map(({ step, changes }) => ({ changes, undone: isUndone(step, doneSteps) }));
  }
  const steps = [...(entry.steps ?? []), ...(entry.questions ?? []).flatMap(answersSaved), ...(entry.lineOffers ?? []).map(lineOfferSaved)];
  if (steps.length > 0) saved.steps = steps;
  if (entry.app !== undefined) saved.app = entry.app;
  if (entry.lyrics) saved.lyrics = [...entry.lyrics];
  if (entry.pictures) saved.pictures = [...entry.pictures];
  if (entry.checklist) saved.checklist = entry.checklist;
  return saved;
}

function savedProposal(link: ProposalLink, accepted: readonly AcceptedProposal[], doneSteps: readonly number[]): PastProposal {
  const accepting = acceptanceOf(link.id, accepted);
  if (!accepting) return { outcome: "setaside", id: link.id };
  const leftOut = accepting.leftOut?.length ? { leftOut: [...accepting.leftOut], id: link.id } : {};
  return {
    outcome: "accepted",
    variation: accepting.variation,
    added: accepting.added,
    undone: acceptanceUndone(accepting.step, doneSteps),
    tracks: [...accepting.tracks],
    ...leftOut,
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
  const { variation, added, step, tracks, leftOut } = accepting;
  return { variation, added, standing: acceptanceStanding(step, doneSteps, redoStep), tracks, leftOut };
}

type PastAccepted = Extract<PastProposal, { outcome: "accepted" }>;

export const pastStanding = ({ undone }: PastSettingsChange | PastAccepted): Standing => (undone ? "gone" : "buried");

export const howAccepted = (proposal: PastProposal): AcceptedCard | undefined =>
  proposal.outcome === "accepted"
    ? { variation: proposal.variation, added: proposal.added, standing: pastStanding(proposal), tracks: proposal.tracks, leftOut: proposal.leftOut }
    : undefined;

export const numberKept = (proposal: PastProposal): number | null => {
  if (proposal.outcome === "setaside") return proposal.id;
  return proposal.outcome === "accepted" ? (proposal.id ?? null) : null;
};

export const inEffect = (standing: Standing) => standing === "latest" || standing === "buried";

export function undoneWords(standing: Standing): string | null {
  if (standing === "undone") return "Undone · ⇧⌘Z brings it back";
  return standing === "gone" ? "Undone" : null;
}

export type ProposalCardState = "open" | "not-applied" | "accepted" | "undone" | "broughtBack" | "setAside" | "discarded";

export interface ClosedCard {
  kept: SetAsideView | undefined;
  broughtBack: boolean;
  seen: readonly TrackRow[] | undefined;
}

export const NOT_KEPT: ClosedCard = { kept: undefined, broughtBack: false, seen: undefined };

const openCardState = ({ notApplied }: ProposalView): ProposalCardState => (notApplied === null ? "open" : "not-applied");

const acceptedCardState = ({ standing }: AcceptedCard): ProposalCardState => (inEffect(standing) ? "accepted" : "undone");

function closedCardState({ kept, broughtBack }: ClosedCard): ProposalCardState {
  if (broughtBack) return "broughtBack";
  return kept ? "setAside" : "discarded";
}

export function proposalCardState(open: ProposalView | null, accepted: AcceptedCard | undefined, closed: ClosedCard = NOT_KEPT): ProposalCardState {
  if (open) return openCardState(open);
  if (accepted) return acceptedCardState(accepted);
  return closedCardState(closed);
}

export interface KeptCards {
  setAside: readonly SetAsideView[];
  broughtBack: ReadonlySet<number>;
  seen: RowsSeen;
}

export const closedCardOf = (id: number, { setAside, broughtBack, seen }: KeptCards): ClosedCard => ({
  kept: setAside.find((kept) => kept.id === id),
  broughtBack: broughtBack.has(id),
  seen: seen.get(id),
});

const WHY_IN_WORDS: Record<WhySetAside, string> = {
  rejected: "Rejected",
  handEdit: "Set aside by an edit",
  undo: "Set aside by undo",
  redo: "Set aside by redo",
  replaced: "Replaced by a newer proposal",
  trackChange: "Set aside by a track change",
  clipChange: "Set aside by a clip change",
  cutOff: "Set aside: the project got too short for it",
  saved: "Set aside when the project was closed",
  leftOut: "Left out when the rest was accepted",
};

export const whySetAsideInWords = (why: WhySetAside) => WHY_IN_WORDS[why];

export const BROUGHT_BACK = "Brought back a proposal from earlier.";

export const changedRows = (rows: readonly PickRow[]): TrackRow[] =>
  rows.filter((row) => row.notes > 0 && !row.leftOut).map(({ name, notes, kinds, summary }) => ({ name, notes, kinds, summary }));

export const leftOutNames = (rows: readonly PickRow[]): string[] => rows.filter((row) => row.leftOut).map((row) => row.name);

export const takesNothing = (open: ProposalView): boolean => open.tracks.length > 0 && open.tracks.every((row) => row.leftOut);

export const canLeaveOut = (open: ProposalView): boolean => open.tracks.length > 1;

export const keptTracks = (kept: SetAsideView): readonly TrackRow[] => changedRows(kept.tracks.map((row) => ({ ...row, leftOut: false })));

export const pickedTracks = (open: ProposalView): readonly TrackRow[] => changedRows(open.tracks);

export const isPickedAlready = (open: ProposalView, trackId: TrackId | null, index: number): boolean =>
  trackId === null ? open.pickedForAll === index : open.tracks.some((row) => row.trackId === trackId && row.picked === index);

export const notesChanged = (tracks: readonly TrackRow[]): number => tracks.reduce((sum, row) => sum + row.notes, 0);

const withCount = (totals: readonly KindCount[], { kind, notes }: KindCount): KindCount[] =>
  totals.some((total) => total.kind === kind)
    ? totals.map((total) => (total.kind === kind ? { kind, notes: total.notes + notes } : total))
    : [...totals, { kind, notes }];

export const kindsChanged = (tracks: readonly TrackRow[]): KindCount[] => tracks.flatMap((row) => row.kinds).reduce(withCount, []);

export type RowsSeen = ReadonlyMap<number, readonly TrackRow[]>;

export const NO_ROWS_SEEN: RowsSeen = new Map();

const sameRows = (a: readonly TrackRow[] | undefined, b: readonly TrackRow[]) => JSON.stringify(a) === JSON.stringify(b);

export function rowsSeen(seen: RowsSeen, open: ProposalView | null, setAside: readonly SetAsideView[]): RowsSeen {
  const shown: [number, readonly TrackRow[]][] = setAside.map((kept) => [kept.id, keptTracks(kept)]);
  if (open) shown.push([open.id, pickedTracks(open)]);
  const changed = shown.filter(([id, rows]) => !sameRows(seen.get(id), rows));
  return changed.length === 0 ? seen : new Map([...seen, ...changed]);
}

export function hasNoCard(proposal: ProposalView, entries: readonly Entry[]): boolean {
  return !entries.some((entry) => entry.proposal?.id === proposal.id);
}

export function writtenButNotCarded(proposal: ProposalView, written: ProposalLink | null, carded: ReadonlySet<number>): boolean {
  return written?.id === proposal.id && !carded.has(proposal.id);
}

const proposalAsSaved = ({ id, pickedForAll, variations }: ProposalView | SetAsideView) => [id, pickedForAll, variations.map((variation) => variation.label)];

const openAsSaved = (open: ProposalView) => [
  ...proposalAsSaved(open),
  open.tracks.map(({ trackId, picked, leftOut, name, notes, kinds, summary }) => [trackId, picked, leftOut, name, notes, kinds, summary]),
];

export const whatIsKeptWithTheChat = (open: ProposalView | null, setAside: readonly SetAsideView[]): string =>
  JSON.stringify([open && openAsSaved(open), setAside.map((kept) => [kept.why, proposalAsSaved(kept)])]);

export type WhenToWrite = "onceLoaded" | "notNow" | "now";

export function whenToWrite(loaded: boolean, unreadable: boolean, itemsHeld: number): WhenToWrite {
  if (!loaded) return "onceLoaded";
  return unreadable && itemsHeld === 0 ? "notNow" : "now";
}

export const fromTheApp = (app: string) => `From ${app}`;

export interface OutsideCards {
  app: string;
  proposal: ProposalLink | undefined;
  settings: readonly SettingsChange[];
  steps: readonly string[];
}

const carriesNothing = ({ proposal, settings, steps }: OutsideCards) => !proposal && settings.length === 0 && steps.length === 0;

const joinsTheLast = (last: Entry | undefined, cards: OutsideCards): last is Entry =>
  last !== undefined && last.app === cards.app && !(last.proposal && cards.proposal);

export const leftWhenTheReplyEnded = (checklist: Checklist | null): Checklist | undefined =>
  checklist === null ? undefined : asLeftWhenTheReplyEnded(checklist);

export const unlessEmpty = <T,>(all: readonly T[]): T[] | undefined => (all.length === 0 ? undefined : [...all]);

function joined(last: Entry, { proposal, settings, steps }: OutsideCards): Entry {
  return {
    ...last,
    proposal: last.proposal ?? proposal,
    settings: unlessEmpty([...(last.settings ?? []), ...settings]),
    steps: unlessEmpty([...(last.steps ?? []), ...steps]),
  };
}

const outsideEntry = (id: number, { app, proposal, settings, steps }: OutsideCards): Entry => ({
  id,
  from: "notice",
  text: fromTheApp(app),
  app,
  proposal,
  settings: unlessEmpty(settings),
  steps: unlessEmpty(steps),
});

export function withOutsideWork(entries: readonly Entry[], cards: OutsideCards, id: number): readonly Entry[] {
  if (carriesNothing(cards)) return entries;
  const last = entries.at(-1);
  if (joinsTheLast(last, cards)) return [...entries.slice(0, -1), joined(last, cards)];
  return [...entries, outsideEntry(id, cards)];
}

export function outsideCardsOf(work: Pick<OutsideWork, "app" | "proposal" | "settings" | "mixed">, carded: ReadonlySet<number>): OutsideCards {
  const proposal = work.proposal !== null && !carded.has(work.proposal) ? { id: work.proposal } : undefined;
  return { app: work.app, proposal, settings: work.settings, steps: work.mixed };
}
