import { useCallback, useMemo, useRef } from "react";

import type { Bridge, Lyrics, LyricsCard } from "../bridge";
import { cardOf, lyricsAsText, nextCardId, withCard, withVersionKept, withVersionMadeCurrent, withYours } from "../model/lyrics";
import type { CardEditing } from "./LyricsCardView";
import type { LyricsListActions } from "./LyricsList";

type ChangeLyrics = (change: (cards: LyricsCard[]) => LyricsCard[]) => void;

export interface LyricsCards {
  cards(): LyricsCard[];
  addCard(words: Lyrics): number;
  makeCurrent(id: number, words: Lyrics): void;
  editing: CardEditing;
  listActions: LyricsListActions;
}

export function useLyricsCards(lyrics: LyricsCard[], changeLyrics: ChangeLyrics, bridge: Pick<Bridge, "copyText">, closeList: () => void): LyricsCards {
  const lyricsNow = useRef<LyricsCard[]>(lyrics);
  lyricsNow.current = lyrics;
  const lastId = useRef(0);

  const cards = useCallback(() => lyricsNow.current, []);
  const changeCard = useCallback(
    (id: number, change: (card: LyricsCard) => LyricsCard) => changeLyrics((all) => withCard(all, id, change)),
    [changeLyrics],
  );
  const addCard = useCallback(
    (words: Lyrics) => {
      const id = nextCardId(lyricsNow.current, lastId.current);
      lastId.current = id;
      changeLyrics((all) => [...all, cardOf(id, Date.now(), words)]);
      return id;
    },
    [changeLyrics],
  );
  const makeCurrent = useCallback(
    (id: number, words: Lyrics) => {
      const now = Date.now();
      const madeCurrent = (all: LyricsCard[]) => withCard(all, id, (card) => withVersionMadeCurrent(card, words, now));
      lyricsNow.current = madeCurrent(lyricsNow.current);
      changeLyrics(madeCurrent);
    },
    [changeLyrics],
  );
  const editing = useMemo(
    (): CardEditing => ({
      onEdit: (id, yours) => changeCard(id, (card) => withYours(card, yours)),
      onKeep: (id) => changeCard(id, (card) => withVersionKept(card, Date.now())),
    }),
    [changeCard],
  );
  const listActions: LyricsListActions = {
    onMakeCurrent: makeCurrent,
    onCopy: (words) => void bridge.copyText(lyricsAsText(words)),
    onClose: closeList,
  };

  return { cards, addCard, makeCurrent, editing, listActions };
}
