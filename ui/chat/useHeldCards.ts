import { useCallback, useRef, useState } from "react";

export interface HeldCards<Cards> {
  cards: Cards;
  held(): Cards;
  show(next: Cards): void;
  added(add: (cards: Cards, id: number) => Cards): number;
}

export function useHeldCards<Cards>(none: Cards): HeldCards<Cards> {
  const [cards, setCards] = useState<Cards>(none);
  const cardsNow = useRef(cards);
  const nextId = useRef(1);

  const held = useCallback(() => cardsNow.current, []);

  const show = useCallback((next: Cards) => {
    cardsNow.current = next;
    setCards(next);
  }, []);

  const added = useCallback(
    (add: (cards: Cards, id: number) => Cards) => {
      const id = nextId.current++;
      show(add(cardsNow.current, id));
      return id;
    },
    [show],
  );

  return { cards, held, show, added };
}
