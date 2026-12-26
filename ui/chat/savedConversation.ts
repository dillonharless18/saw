import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import type { Bridge, ChatSaved, ChatSummary, LyricsCard, SavedChatEntry } from "../bridge";
import { messageOf } from "../errors";
import { CHAT_ON_REOPEN_AS_BUILT, type ChatOnReopen } from "../model/chatOnReopen";
import { savedEntry, whenToWrite, type AcceptedProposal, type Entry, type WhenToWrite } from "./entries";
import { isWaitingForFirstSave } from "./waitingForFirstSave";
import { MOST_PICTURE_DATA_KEPT, newestPicturesWithin } from "./pictures";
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
  summary: ChatSummary | null;
  onReopen: ChatOnReopen;
  earlierOnScreen: boolean;
  storageError: string | null;
  conversationLength: number;
  whenLoaded(): Promise<void>;
  save(): Promise<ConversationSaved>;
  forget(): void;
  keepSummary(summary: ChatSummary): void;
  lyrics: LyricsCard[];
  changeLyrics(change: (cards: LyricsCard[]) => LyricsCard[]): void;
}

interface LoadToWaitFor {
  loaded: Promise<void>;
  markLoaded(): void;
}

function aLoadToWaitFor(): LoadToWaitFor {
  let markLoaded = () => {};
  const loaded = new Promise<void>((done) => (markLoaded = done));
  return { loaded, markLoaded };
}

const sentTextOf = (conversation: readonly SavedChatEntry[], lyrics: readonly LyricsCard[], summary: ChatSummary | null) =>
  JSON.stringify([conversation, lyrics, summary]);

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
  const [lyrics, setLyrics] = useState<LyricsCard[]>([]);
  const [summary, setSummary] = useState<ChatSummary | null>(null);
  const [onReopen, setOnReopen] = useState<ChatOnReopen>(CHAT_ON_REOPEN_AS_BUILT);
  const [storageError, setStorageError] = useState<string | null>(null);
  const lastSent = useRef<string | null>(null);
  const keptNow = useRef(keptKey);
  keptNow.current = keptKey;
  const keptLastSent = useRef(keptKey);
  const unreadableOnDisk = useRef(false);

  useEffect(function loadTheSavedConversation() {
    let current = true;
    const choice = bridge.chatOnReopen().catch(() => CHAT_ON_REOPEN_AS_BUILT);
    Promise.all([bridge.loadChat(), bridge.loadLyrics(), bridge.loadChatSummary(), choice])
      .then(([saved, savedLyrics, savedSummary, chosen]) => {
        if (!current) return;
        setOnReopen(chosen);
        lastSent.current = sentTextOf(saved, savedLyrics, savedSummary);
        keptLastSent.current = keptNow.current;
        setEarlier(saved);
        setSummary(savedSummary);
        setLyrics((madeWhileLoading) => [...savedLyrics, ...madeWhileLoading]);
      })
      .catch((error) => {
        if (!current) return;
        setStorageError(`${messageOf(error)}. It will be replaced when this conversation is next saved.`);
        unreadableOnDisk.current = true;
        lastSent.current = sentTextOf([], [], null);
        setEarlier([]);
      });
    return () => {
      current = false;
    };
  }, [bridge]);

  const conversation = useMemo(
    (): SavedChatEntry[] =>
      newestPicturesWithin([...(earlier ?? []), ...entries.map((entry) => savedEntry(entry, accepted, doneSteps))], MOST_PICTURE_DATA_KEPT),
    [earlier, entries, accepted, doneSteps],
  );
  const conversationText = useMemo(() => sentTextOf(conversation, lyrics, summary), [conversation, lyrics, summary]);
  const writeAskedBeforeLoaded = useRef(false);
  const loaded = earlier !== null;
  const [load] = useState(aLoadToWaitFor);
  useEffect(function letWaitingAnswersGoOnceLoaded() {
    if (loaded) load.markLoaded();
  }, [loaded, load]);
  const earlierOnScreen = earlier !== null && earlier.length > 0;
  const writes = useRef(NO_WRITES_IN_FLIGHT);
  const [writesSettled, setWritesSettled] = useState(0);
  const [latestWriteOutcome, setLatestWriteOutcome] = useState<ChatSaved | null>(null);
  const waitingForFirstSave = isWaitingForFirstSave(latestWriteOutcome, { conversation, lyrics });
  useEffect(() => onWaitingForFirstSave(waitingForFirstSave), [onWaitingForFirstSave, waitingForFirstSave]);

  function write(): Promise<ConversationSaved> {
    const when = whenToWrite(loaded, unreadableOnDisk.current, conversation.length + lyrics.length);
    if (when === "onceLoaded") writeAskedBeforeLoaded.current = true;
    return when === "now" ? writeNow() : Promise.resolve(when);
  }

  async function writeNow(): Promise<ConversationSaved> {
    const [started, thisWrite] = aWriteStarts(writes.current);
    writes.current = started;
    lastSent.current = conversationText;
    keptLastSent.current = keptKey;
    try {
      const outcome = await bridge.saveChat(conversation, lyrics, summary);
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
      void latestWrite.current();
    }
  }, [loaded, conversationText, keptKey]);

  useEffect(function writeWhatWaitedOnceTheMusicIsSaved() {
    const when = whenToWriteWhatWaited(musicUnsaved, latestWriteOutcome, writes.current.stillOpen);
    const [waiting, due] = whatWaitedIsDue(writes.current, when);
    writes.current = waiting;
    if (due) void latestWrite.current();
  }, [musicUnsaved, latestWriteOutcome, writesSettled]);

  function forget() {
    setEarlier([]);
    setSummary(null);
    setStorageError(null);
  }

  const whenLoaded = useCallback(() => load.loaded, [load]);

  return {
    earlier,
    summary,
    onReopen,
    earlierOnScreen,
    storageError,
    conversationLength: conversation.length,
    whenLoaded,
    save,
    forget,
    keepSummary: setSummary,
    lyrics,
    changeLyrics: setLyrics,
  };
}
