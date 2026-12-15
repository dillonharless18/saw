export type MemoryCardState = { now: "asked" } | { now: "keeping" } | { now: "kept" } | { now: "rejected" } | { now: "refused"; why: string };

export interface MemoryCard {
  fact: string;
  state: MemoryCardState;
}

export type MemoryCards = ReadonlyMap<number, MemoryCard>;

export const NO_MEMORY_CARDS: MemoryCards = new Map();

export const ASKED: MemoryCardState = { now: "asked" };

export const isAnswerable = (state: MemoryCardState) => state.now === "asked" || state.now === "refused";

export function withCard(cards: MemoryCards, id: number, fact: string): MemoryCards {
  return new Map(cards).set(id, { fact, state: ASKED });
}

export function withState(cards: MemoryCards, id: number, state: MemoryCardState): MemoryCards {
  const card = cards.get(id);
  return card ? new Map(cards).set(id, { ...card, state }) : cards;
}
