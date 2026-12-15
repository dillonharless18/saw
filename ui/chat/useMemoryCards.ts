import { useCallback, useRef, useState } from "react";

import type { Bridge } from "../bridge";
import { messageOf } from "../errors";
import { dateOf } from "../model/preferences";
import { isAnswerable, NO_MEMORY_CARDS, withCard, withState, type MemoryCards, type MemoryCardState } from "./memoryCards";

export interface MemoryCardsShown {
  cards: MemoryCards;
  propose(fact: string): number;
  accept(id: number): void;
  reject(id: number): void;
}

export function useMemoryCards(bridge: Pick<Bridge, "changePreferences">, today: () => Date = () => new Date()): MemoryCardsShown {
  const [cards, setCards] = useState<MemoryCards>(NO_MEMORY_CARDS);
  const cardsNow = useRef(cards);
  const nextId = useRef(1);

  const show = useCallback((next: MemoryCards) => {
    cardsNow.current = next;
    setCards(next);
  }, []);

  const settle = useCallback((id: number, state: MemoryCardState) => show(withState(cardsNow.current, id, state)), [show]);

  const propose = useCallback(
    (fact: string) => {
      const id = nextId.current++;
      show(withCard(cardsNow.current, id, fact));
      return id;
    },
    [show],
  );

  const answerable = (id: number) => {
    const card = cardsNow.current.get(id);
    return card && isAnswerable(card.state) ? card : null;
  };

  const accept = (id: number) => {
    const card = answerable(id);
    if (!card) return;
    settle(id, { now: "keeping" });
    bridge.changePreferences({ action: "add", text: card.fact, added: dateOf(today()) }).then(
      () => settle(id, { now: "kept" }),
      (why: unknown) => settle(id, { now: "refused", why: messageOf(why) }),
    );
  };

  const reject = (id: number) => {
    if (answerable(id)) settle(id, { now: "rejected" });
  };

  return { cards, propose, accept, reject };
}
