import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import type { Bridge, ChatSaved, SavedChatEntry } from "../bridge";
import { messageOf } from "../errors";
import { savedEntry, whenToWrite, type AcceptedProposal, type Entry } from "./entries";
import { isWaitingForFirstSave } from "./waitingForFirstSave";
import { whenToWriteWhatWaited } from "./waitingForMusicSave";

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
  const lastSent = useRef<string | null>(null);
  const unreadableOnDisk = useRef(false);
  const writeAskedBeforeLoaded = useRef(false);
  const loaded = earlier !== null;
  const earlierOnScreen = earlier !== null && earlier.length > 0;
  const writesStarted = useRef(0);
  const writesUnanswered = useRef(0);
  const writeWhatWaitedOnceAnswered = useRef(false);
  const [writesSettled, setWritesSettled] = useState(0);
  const latestWriteAnswered = useRef(0);
  const [latestWriteOutcome, setLatestWriteOutcome] = useState<ChatSaved | null>(null);
  const waitingForFirstSave = isWaitingForFirstSave(latestWriteOutcome, conversation);
  useEffect(() => onWaitingForFirstSave(waitingForFirstSave), [onWaitingForFirstSave, waitingForFirstSave]);

  async function write(): Promise<WhyNotSaved> {
    const when = whenToWrite(loaded, unreadableOnDisk.current, conversation.length);
    if (when === "onceLoaded") writeAskedBeforeLoaded.current = true;
    if (when !== "now") return null;
    const thisWrite = ++writesStarted.current;
    writesUnanswered.current += 1;
    lastSent.current = conversationText;
    try {
      const outcome = await bridge.saveChat(conversation);
      if (outcome === "written") unreadableOnDisk.current = false;
      if (thisWrite > latestWriteAnswered.current) {
        latestWriteAnswered.current = thisWrite;
        setLatestWriteOutcome(outcome);
      }
      setStorageError(null);
      return null;
    } catch (error) {
      const why = messageOf(error);
      setStorageError(why);
      return why;
    } finally {
      writesUnanswered.current -= 1;
      if (writesUnanswered.current === 0 && writeWhatWaitedOnceAnswered.current) {
        writeWhatWaitedOnceAnswered.current = false;
        setWritesSettled((settled) => settled + 1);
      }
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
    const when = whenToWriteWhatWaited(musicUnsaved, latestWriteOutcome, writesUnanswered.current);
    if (when === "onceAnswered") writeWhatWaitedOnceAnswered.current = true;
    if (when === "now") latestWrite.current();
  }, [musicUnsaved, latestWriteOutcome, writesSettled]);

  function forget() {
    setEarlier([]);
    setStorageError(null);
  }

  return { earlier, earlierOnScreen, storageError, conversationLength: conversation.length, save, forget };
}
