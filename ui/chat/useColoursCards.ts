import { useCallback, useRef, useState } from "react";

import type { Bridge } from "../bridge";
import { messageOf } from "../errors";
import type { ColoursChanged } from "../themes/coloursByClaude";
import { freeName, nameProblem, savedAs } from "../themes/yours";
import { useEveryColourTheme, useKeptColourTheme } from "../useColourTheme";
import { NO_COLOURS_CARDS, OPEN, withColoursCard, withColoursState, type ColoursCards, type ColoursCardState } from "./coloursCards";

export type ColoursCardsBridge = Pick<Bridge, "colourTheme" | "setColourTheme" | "onColourTheme" | "yourColourThemes" | "keepYourColourThemes" | "onYourColourThemes">;

export interface ColoursAnswers {
  keep(id: number): void;
  putBack(id: number): void;
  saveAs(id: number, name: string): void;
}

export interface ColoursCardsShown extends ColoursAnswers {
  cards: ColoursCards;
  keptNow: string | null;
  nameToStart(asked: string): string;
  add(changed: ColoursChanged): number;
}

export function useColoursCards(bridge: ColoursCardsBridge): ColoursCardsShown {
  const { colourTheme: keptNow } = useKeptColourTheme(bridge);
  const { yours } = useEveryColourTheme(bridge);
  const [cards, setCards] = useState<ColoursCards>(NO_COLOURS_CARDS);
  const cardsNow = useRef(cards);
  const nextId = useRef(1);

  const settle = useCallback((id: number, state: ColoursCardState) => {
    cardsNow.current = withColoursState(cardsNow.current, id, state);
    setCards(cardsNow.current);
  }, []);

  const add = useCallback((changed: ColoursChanged) => {
    const id = nextId.current++;
    cardsNow.current = withColoursCard(cardsNow.current, id, changed);
    setCards(cardsNow.current);
    return id;
  }, []);

  const answering = useCallback(
    (id: number, work: (changed: ColoursChanged) => Promise<ColoursCardState>) => {
      const card = cardsNow.current.get(id);
      if (!card || card.state.now !== "open") return;
      settle(id, { now: "busy" });
      work(card.changed).then(
        (state) => settle(id, state),
        (why: unknown) => settle(id, { ...OPEN, why: messageOf(why) }),
      );
    },
    [settle],
  );

  const keep = useCallback((id: number) => answering(id, async () => ({ now: "kept" })), [answering]);

  const putBack = useCallback(
    (id: number) =>
      answering(id, async ({ before }) => {
        await bridge.setColourTheme(before);
        return { now: "putBack" };
      }),
    [answering, bridge],
  );

  const saveAs = useCallback(
    (id: number, name: string) =>
      answering(id, async ({ theme }) => {
        if (theme === null) return { now: "kept" };
        const change = savedAs(await bridge.yourColourThemes(), name, theme);
        if (!change.ok) return { ...OPEN, why: change.why };
        await bridge.keepYourColourThemes(change.kept);
        return { now: "saved", as: change.kept.colourTheme };
      }),
    [answering, bridge],
  );

  const nameToStart = (asked: string) => (nameProblem(asked, yours) === null ? asked.trim() : freeName(yours));

  return { cards, keptNow, nameToStart, add, keep, putBack, saveAs };
}
