import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import type { Bridge, ChatSaved, Lyrics, SavedChatEntry } from "../bridge";
import { messageOf } from "../errors";
import { savedEntry, whenToWrite, type AcceptedProposal, type Entry, type WhenToWrite } from "./entries";
import { withYours } from "./lyrics";
import { isWaitingForFirstSave } from "./waitingForFirstSave";
import { whenToWriteWhatWaited } from "./waitingForMusicSave";
import {
  aWriteEnds,
  aWriteIsAnswered,
  aWriteStarts,
  NO_WRITES_IN_FLIGHT,
  whatWaitedIsDue,
} from "./writesInFlight";

export interface ConversationNotWritten {
  failed: string;
}

export type ConversationSaved = ChatSaved | Exclude<WhenToWrite, "now"> | ConversationNotWritten;

export const notWritten = (saved: ConversationSaved): saved is ConversationNotWritten => typeof saved === "object";

export interface SavedConversationInputs {
  bridge: Bridge;
  entries: readonly Entry[];
  accepted: readonly AcceptedProposal[];
  doneSteps: readonly number[];
  keptKey: string;
  musicUnsaved: boolean;
  onWaitingForFirstSave(waiting: boolean): void;
}

export interface SavedConversation {
  earlier: SavedChatEntry[] | null;
  earlierOnScreen: boolean;
  storageError: string | null;
  conversationLength: number;
  save(): Promise<ConversationSaved>;
  forget(): void;
  editEarlierLyrics(entry: number, card: number, yours: Lyrics): void;
}

export function useSavedConversation({
  bridge,
  entries,
  accepted,
  doneSteps,
  keptKey,
  musicUnsaved,
  onWaitingForFirstSave,
}: SavedConversationInputs): SavedConversation {
  const [earlier, setEarlier] = useState<SavedChatEntry[] | null>(null);
  const [storageError, setStorageError] = useState<string | null>(null);
  const lastSent = useRef<string | null>(null);
  const keptNow = useRef(keptKey);
  keptNow.current = keptKey;
  const keptLastSent = useRef(keptKey);
  const unreadableOnDisk = useRef(false);

  useEffect(function loadTheSavedConversation() {
    let current = true;
    bridge
      .loadChat()
      .then((saved) => {
        if (!current) return;
        lastSent.current = JSON.stringify(saved);
        keptLastSent.current = keptNow.current;
        setEarlier(saved);
      })
      .catch((error) => {
        if (!current) return;
        setStorageError(`${messageOf(error)}. It will be replaced when this conversation is next saved.`);
        unreadableOnDisk.current = true;
        lastSent.current = JSON.stringify([]);
        setEarlier([]);
      });
    return () => {
      current = false;
    };
  }, [bridge]);

  const conversation = useMemo(
    (): SavedChatEntry[] => [
      ...(earlier ?? []),
      ...entries.map((entry) => savedEntry(entry, accepted, doneSteps)),
    ],
    [earlier, entries, accepted, doneSteps],
  );
  const conversationText = useMemo(() => JSON.stringify(conversation), [conversation]);
  const writeAskedBeforeLoaded = useRef(false);
  const loaded = earlier !== null;
  const earlierOnScreen = earlier !== null && earlier.length > 0;
  const writes = useRef(NO_WRITES_IN_FLIGHT);
  const [writesSettled, setWritesSettled] = useState(0);
  const [latestWriteOutcome, setLatestWriteOutcome] = useState<ChatSaved | null>(null);
  const waitingForFirstSave = isWaitingForFirstSave(latestWriteOutcome, conversation);
  useEffect(() => onWaitingForFirstSave(waitingForFirstSave), [onWaitingForFirstSave, waitingForFirstSave]);

  function write(): Promise<ConversationSaved> {
    const when = whenToWrite(loaded, unreadableOnDisk.current, conversation.length);
    if (when === "onceLoaded") writeAskedBeforeLoaded.current = true;
    return when === "now" ? writeNow() : Promise.resolve(when);
  }

  async function writeNow(): Promise<ConversationSaved> {
    const [started, thisWrite] = aWriteStarts(writes.current);
    writes.current = started;
    lastSent.current = conversationText;
    keptLastSent.current = keptKey;
    try {
      const outcome = await bridge.saveChat(conversation);
      if (outcome === "written") unreadableOnDisk.current = false;
      const [answered, latest] = aWriteIsAnswered(writes.current, thisWrite);
      writes.current = answered;
      if (latest) setLatestWriteOutcome(outcome);
      setStorageError(null);
      return outcome;
    } catch (error) {
      const why = messageOf(error);
      setStorageError(why);
      return { failed: why };
    } finally {
      const [ended, due] = aWriteEnds(writes.current);
      writes.current = ended;
      if (due) setWritesSettled((settled) => settled + 1);
    }
  }
  const latestWrite = useRef(write);
  latestWrite.current = write;
  const save = useCallback(() => latestWrite.current(), []);

  useEffect(function keepTheSavedConversationCurrent() {
    if (!loaded) return;
    if (conversationText !== lastSent.current || keptKey !== keptLastSent.current || writeAskedBeforeLoaded.current) {
      writeAskedBeforeLoaded.current = false;
      latestWrite.current();
    }
  }, [loaded, conversationText, keptKey]);

  useEffect(function writeWhatWaitedOnceTheMusicIsSaved() {
    const when = whenToWriteWhatWaited(musicUnsaved, latestWriteOutcome, writes.current.stillOpen);
    const [waiting, due] = whatWaitedIsDue(writes.current, when);
    writes.current = waiting;
    if (due) latestWrite.current();
  }, [musicUnsaved, latestWriteOutcome, writesSettled]);

  function forget() {
    setEarlier([]);
    setStorageError(null);
  }

  const editEarlierLyrics = useCallback((entry: number, card: number, yours: Lyrics) => {
    setEarlier((all) => all && all.map((each, place) => (place === entry ? withYours(each, card, yours) : each)));
  }, []);

  return { earlier, earlierOnScreen, storageError, conversationLength: conversation.length, save, forget, editEarlierLyrics };
}
