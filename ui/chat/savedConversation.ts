import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import type { Bridge, ChatSaved, SavedChatEntry } from "../bridge";
import { messageOf } from "../errors";
import { savedEntry, whenToWrite, type AcceptedProposal, type Entry } from "./entries";
import { isWaitingForFirstSave } from "./waitingForFirstSave";
import { whenToWriteWhatWaited } from "./waitingForMusicSave";
import {
  aWriteEnds,
  aWriteIsAnswered,
  aWriteStarts,
  NO_WRITES_IN_FLIGHT,
  whatWaitedWaitsForTheOpenWrites,
  type Stepped,
} from "./writesInFlight";

export type WhyNotSaved = string | null;

export interface SavedConversationInputs {
  bridge: Bridge;
  entries: readonly Entry[];
  accepted: readonly AcceptedProposal[];
  doneSteps: readonly number[];
  musicUnsaved: boolean;
  onWaitingForFirstSave(waiting: boolean): void;
}

export interface SavedConversation {
  earlier: SavedChatEntry[] | null;
  earlierOnScreen: boolean;
  storageError: string | null;
  conversationLength: number;
  save(): Promise<WhyNotSaved>;
  forget(): void;
}

export function useSavedConversation({
  bridge,
  entries,
  accepted,
  doneSteps,
  musicUnsaved,
  onWaitingForFirstSave,
}: SavedConversationInputs): SavedConversation {
  const [earlier, setEarlier] = useState<SavedChatEntry[] | null>(null);
  const [storageError, setStorageError] = useState<string | null>(null);
  const lastSent = useRef<string | null>(null);
  const unreadableOnDisk = useRef(false);

  useEffect(function loadTheSavedConversation() {
    let current = true;
    bridge
      .loadChat()
      .then((saved) => {
        if (!current) return;
        lastSent.current = JSON.stringify(saved);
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

  function recorded<Said>([next, said]: Stepped<Said>): Said {
    writes.current = next;
    return said;
  }

  function write(): Promise<WhyNotSaved> {
    const when = whenToWrite(loaded, unreadableOnDisk.current, conversation.length);
    if (when === "onceLoaded") writeAskedBeforeLoaded.current = true;
    return when === "now" ? writeNow() : Promise.resolve(null);
  }

  async function writeNow(): Promise<WhyNotSaved> {
    const thisWrite = recorded(aWriteStarts(writes.current));
    lastSent.current = conversationText;
    try {
      const outcome = await bridge.saveChat(conversation);
      if (outcome === "written") unreadableOnDisk.current = false;
      if (recorded(aWriteIsAnswered(writes.current, thisWrite))) setLatestWriteOutcome(outcome);
      setStorageError(null);
      return null;
    } catch (error) {
      const why = messageOf(error);
      setStorageError(why);
      return why;
    } finally {
      if (recorded(aWriteEnds(writes.current))) setWritesSettled((settled) => settled + 1);
    }
  }
  const latestWrite = useRef(write);
  latestWrite.current = write;
  const save = useCallback(() => latestWrite.current(), []);

  useEffect(function keepTheSavedConversationCurrent() {
    if (!loaded) return;
    if (conversationText !== lastSent.current || writeAskedBeforeLoaded.current) {
      writeAskedBeforeLoaded.current = false;
      latestWrite.current();
    }
  }, [loaded, conversationText]);

  useEffect(function writeWhatWaitedOnceTheMusicIsSaved() {
    const when = whenToWriteWhatWaited(musicUnsaved, latestWriteOutcome, writes.current.stillOpen);
    if (when === "onceAnswered") writes.current = whatWaitedWaitsForTheOpenWrites(writes.current);
    if (when === "now") latestWrite.current();
  }, [musicUnsaved, latestWriteOutcome, writesSettled]);

  function forget() {
    setEarlier([]);
    setStorageError(null);
  }

  return { earlier, earlierOnScreen, storageError, conversationLength: conversation.length, save, forget };
}
