import { useCallback, useRef, useState } from "react";

import type { Bridge } from "../bridge";
import { messageOf } from "../errors";
import { dateOf } from "../model/preferences";
import { isAnswerable, NO_REMEMBER_CARDS, withCard, withState, type RememberCards, type RememberCardState } from "./rememberCards";

export interface RememberCardsShown {
  cards: RememberCards;
  propose(fact: string): number;
  accept(id: number): void;
  reject(id: number): void;
}

export function useRememberCards(bridge: Pick<Bridge, "changePreferences">, today: () => Date = () => new Date()): RememberCardsShown {
  const [cards, setCards] = useState<RememberCards>(NO_REMEMBER_CARDS);
  const cardsNow = useRef(cards);
  const nextId = useRef(1);

  const show = useCallback((next: RememberCards) => {
    cardsNow.current = next;
    setCards(next);
  }, []);

  const settle = useCallback((id: number, state: RememberCardState) => show(withState(cardsNow.current, id, state)), [show]);

  const propose = useCallback(
    (fact: string) => {
      const id = nextId.current++;
      show(withCard(cardsNow.current, id, fact));
      return id;
    },
    [show],
  );

  const answerable = useCallback((id: number) => {
    const card = cardsNow.current.get(id);
    return card && isAnswerable(card.state) ? card : null;
  }, []);

  const accept = useCallback((id: number) => {
    const card = answerable(id);
    if (!card) return;
    settle(id, { now: "keeping" });
    bridge.changePreferences({ action: "add", text: card.fact, added: dateOf(today()) }).then(
      () => settle(id, { now: "kept" }),
      (why: unknown) => settle(id, { now: "refused", why: messageOf(why) }),
    );
  }, [answerable, bridge, settle, today]);

  const reject = useCallback(
    (id: number) => {
      if (answerable(id)) settle(id, { now: "rejected" });
    },
    [answerable, settle],
  );

  return { cards, propose, accept, reject };
}
