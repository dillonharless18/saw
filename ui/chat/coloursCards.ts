import type { ColoursChanged } from "../themes/coloursByClaude";

export type ColoursCardState =
  | { now: "open"; why: string | null }
  | { now: "busy" }
  | { now: "kept" }
  | { now: "changedSince" }
  | { now: "putBack" }
  | { now: "saved"; as: string };

export interface ColoursCard {
  changed: ColoursChanged;
  state: ColoursCardState;
}

export type ColoursCards = ReadonlyMap<number, ColoursCard>;

export const NO_COLOURS_CARDS: ColoursCards = new Map();

export const OPEN: Extract<ColoursCardState, { now: "open" }> = { now: "open", why: null };

const SINCE: ColoursCardState = { now: "changedSince" };

const settledSince = (card: ColoursCard): ColoursCard => (card.state.now === "open" ? { ...card, state: SINCE } : card);

export const withColoursCard = (cards: ColoursCards, id: number, changed: ColoursChanged): ColoursCards =>
  new Map([...cards].map(([held, card]) => [held, settledSince(card)] as const)).set(id, { changed, state: OPEN });

export function withColoursState(cards: ColoursCards, id: number, state: ColoursCardState): ColoursCards {
  const card = cards.get(id);
  return card ? new Map(cards).set(id, { ...card, state }) : cards;
}

export type ColoursCardShows = "buttons" | "busy" | "changedSince" | "kept" | "putBack" | "saved";

export function coloursCardShows({ changed, state }: ColoursCard, keptNow: string | null): ColoursCardShows {
  if (state.now === "busy") return "busy";
  if (state.now !== "open") return state.now;
  return keptNow === null || keptNow === changed.keep ? "buttons" : "changedSince";
}
