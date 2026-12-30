import { useCallback, useMemo, useRef } from "react";

import type { Bridge, Lyrics, LyricsCard } from "../bridge";
import { isUntouchedNew, withoutUntouchedNew, cardOf, lyricsAsText, NEW_LYRICS, type WrittenBy, nextCardId, usersCardOf, withCard, withVersionKept, withVersionKeptThenEdit, withVersionMadeCurrent, withYours } from "../model/lyrics";
import { withLineUsed } from "../model/lineOffers";
import type { CardEditing } from "./LyricsCardView";
import type { LyricsListActions } from "./LyricsList";

const CARD_MADE: Record<WrittenBy, (id: number, made: number, words: Lyrics) => LyricsCard> = { claude: cardOf, user: usersCardOf };

type ChangeLyrics = (change: (cards: LyricsCard[]) => LyricsCard[]) => void;

export interface LyricsCards {
  cards(): LyricsCard[];
  addCard(words: Lyrics, by: WrittenBy): number;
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
    (words: Lyrics, by: WrittenBy) => {
      const id = nextCardId(lyricsNow.current, lastId.current);
      lastId.current = id;
      const made = CARD_MADE[by](id, Date.now(), words);
      lyricsNow.current = [...lyricsNow.current, made];
      changeLyrics((all) => [...all, made]);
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
      onRemove: (id, yours) => changeCard(id, (card) => withVersionKeptThenEdit(card, yours, Date.now())),
      onUseLine: (offer, words) => changeCard(offer.card, (card) => withLineUsed(card, offer, words, Date.now())),
    }),
    [changeCard],
  );
  const dropUntouchedNew = () => {
    if (lyricsNow.current.some(isUntouchedNew)) changeLyrics(withoutUntouchedNew);
  };
  const listActions: LyricsListActions = {
    onMakeCurrent: makeCurrent,
    onCopy: (words) => void bridge.copyText(lyricsAsText(words)),
    onClose: () => {
      dropUntouchedNew();
      closeList();
    },
    onBack: dropUntouchedNew,
    onNew: () => {
      dropUntouchedNew();
      return addCard(NEW_LYRICS, "user");
    },
  };

  return { cards, addCard, makeCurrent, editing, listActions };
}
