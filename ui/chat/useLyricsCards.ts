import { useCallback, useMemo, useRef, useState } from "react";

import type { Bridge, Lyrics, LyricsCard } from "../bridge";
import { cardOf, lyricsAsText, nextCardId, withCard, withVersionKept, withVersionMadeCurrent, withYours } from "../model/lyrics";
import type { LyricsEditing } from "./LyricsCardView";
import type { LyricsListActions } from "./LyricsList";

type ChangeLyrics = (change: (cards: LyricsCard[]) => LyricsCard[]) => void;

export interface LyricsCards {
  cards(): LyricsCard[];
  addCard(words: Lyrics): number;
  makeCurrent(id: number, words: Lyrics): void;
  editing: LyricsEditing;
  listActions: LyricsListActions;
  listShown: boolean;
  toggleList(): void;
}

export function useLyricsCards(lyrics: LyricsCard[], changeLyrics: ChangeLyrics, bridge: Pick<Bridge, "copyText">): LyricsCards {
  const lyricsNow = useRef<LyricsCard[]>(lyrics);
  lyricsNow.current = lyrics;
  const lastId = useRef(0);
  const [listShown, setListShown] = useState(false);

  const cards = useCallback(() => lyricsNow.current, []);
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
    (): LyricsEditing => ({
      onEdit: (id, yours) => changeLyrics((all) => withCard(all, id, (card) => withYours(card, yours))),
      onKeep: (id) => changeLyrics((all) => withCard(all, id, (card) => withVersionKept(card, Date.now()))),
    }),
    [changeLyrics],
  );
  const listActions: LyricsListActions = {
    onMakeCurrent: makeCurrent,
    onCopy: (words) => void bridge.copyText(lyricsAsText(words)),
    onClose: () => setListShown(false),
  };

  return { cards, addCard, makeCurrent, editing, listActions, listShown, toggleList: () => setListShown((shown) => !shown) };
}
