export type RememberCardState = { now: "asked" } | { now: "keeping" } | { now: "kept" } | { now: "rejected" } | { now: "refused"; why: string };

export interface RememberCard {
  fact: string;
  state: RememberCardState;
}

export type RememberCards = ReadonlyMap<number, RememberCard>;

export const NO_REMEMBER_CARDS: RememberCards = new Map();

export const ASKED: RememberCardState = { now: "asked" };

export const isAnswerable = (state: RememberCardState) => state.now === "asked" || state.now === "refused";

export function withCard(cards: RememberCards, id: number, fact: string): RememberCards {
  return new Map(cards).set(id, { fact, state: ASKED });
}

export function withState(cards: RememberCards, id: number, state: RememberCardState): RememberCards {
  const card = cards.get(id);
  return card ? new Map(cards).set(id, { ...card, state }) : cards;
}
