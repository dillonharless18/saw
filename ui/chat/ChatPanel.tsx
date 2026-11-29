import { useEffect, useImperativeHandle, useMemo, useRef, useState, type ReactNode, type Ref, type RefObject } from "react";

import type { ViewChange, ViewChanged } from "../viewChange";
import type {
  Bridge,
  ChatSaved,
  Hearing,
  NoteRef,
  ProjectView,
  ProposalView,
  SavedChatEntry,
  ScaleInfo,
  SettingsResult,
  SoundView,
} from "../bridge";
import { messageOf } from "../errors";
import { ask, type ChatEvent } from "../model/chat";
import type { ModelMessage, ModelProvider } from "../model/provider";
import { claudeTools } from "../model/tools";
import {
  claimCards,
  hasNoCard,
  savedEntry,
  standingOf,
  whenToWrite,
  writtenButNotCarded,
  type AcceptedProposal,
  type Entry,
  type ProposalLink,
  type SettingsChange,
} from "./entries";
import { ChatHeader, ClearConfirm, DraftBox, EarlierDivider, EmptyHint, KeyForm, LiveReply } from "./ChatParts";
import { EarlierConversation } from "./EarlierConversation";
import { ProposalCard, type ProposalAnswers } from "./ProposalCard";
import { SettingsCard } from "./SettingsCard";
import { draftKey, draftPlaceholder, keepsEnterOutOfTheBox, type DraftKeyAction } from "./draftKeys";
import { canClear, showsEmptyHint, type PanelState } from "./panelRules";
import { questionContext } from "./questionContext";
import { failureSaid, outcomeSaid } from "./replyOutcome";
import { SYSTEM_PROMPT, withContext } from "./systemPrompt";
import { describeToolCall } from "./toolActivity";
import { isWaitingForFirstSave } from "./waitingForFirstSave";

export type { AcceptedProposal } from "./entries";

interface Pending {
  text: string;
  activity: string | null;
}

interface Reply {
  stop(): void;
  settled: Promise<void>;
}

type ApiKey = { status: "loading" } | { status: "entering"; current: string | null } | { status: "ready"; value: string };

export type WhyNotSaved = string | null;

export interface ChatHandle {
  save(): Promise<WhyNotSaved>;
  stop(): void;
}

export interface ChatPanelProps {
  ref?: Ref<ChatHandle>;
  bridge: Bridge;
  selection: readonly NoteRef[];
  showing: number | null;
  grid: string;
  inView: string | null;
  onView(change: ViewChange): Promise<ViewChanged>;
  createProvider(apiKey: string): ModelProvider;
  scales: readonly ScaleInfo[];
  sounds: readonly SoundView[];
  inputRef: RefObject<HTMLTextAreaElement | HTMLInputElement | null>;
  proposal: ProposalView | null;
  accepted: readonly AcceptedProposal[];
  doneSteps: readonly number[];
  redoStep: number | null;
  onUndoStep(step: number): void;
  onBusy?(busy: boolean): void;
  onWaitingForFirstSave(waiting: boolean): void;
  onProject(project: ProjectView): void;
  onAccept(): void;
  onReject(): void;
  onHear(side: Hearing): void;
  onSelectVariation(index: number): void;
}

const nothing = () => {};

interface CurrentEntryProps {
  entry: Entry;
  open: ProposalView | null;
  accepted: readonly AcceptedProposal[];
  answers: ProposalAnswers;
  settingsCard(change: SettingsChange): ReactNode;
}

function CurrentEntry({ entry, open, accepted, answers, settingsCard }: CurrentEntryProps) {
  const { proposal } = entry;
  return (
    <div data-entry className={`chat-entry from-${entry.from}`}>
      {entry.text}
      {proposal && (
        <ProposalCard
          open={open?.id === proposal.id ? open : null}
          accepted={accepted.find((a) => a.id === proposal.id)}
          {...answers}
        />
      )}
      {entry.settings?.map(settingsCard)}
    </div>
  );
}

function StillOpen({ proposal, answers }: { proposal: ProposalView; answers: ProposalAnswers }) {
  return (
    <div data-entry className="chat-entry from-notice">
      This proposal is still open.
      <ProposalCard open={proposal} accepted={undefined} {...answers} />
    </div>
  );
}

export function ChatPanel({
  ref,
  bridge,
  selection,
  showing,
  grid,
  inView,
  onView,
  createProvider,
  scales,
  sounds,
  inputRef,
  proposal,
  accepted,
  doneSteps,
  redoStep,
  onUndoStep,
  onBusy,
  onWaitingForFirstSave,
  onProject,
  onAccept,
  onReject,
  onHear,
  onSelectVariation,
}: ChatPanelProps) {
  const [key, setKey] = useState<ApiKey>({ status: "loading" });
  const [keyDraft, setKeyDraft] = useState("");
  const [keyError, setKeyError] = useState<string | null>(null);
  const [entries, setEntries] = useState<Entry[]>([]);
  const [earlier, setEarlier] = useState<SavedChatEntry[] | null>(null);
  const [storageError, setStorageError] = useState<string | null>(null);
  const [confirmingClear, setConfirmingClear] = useState(false);
  const [pending, setPending] = useState<Pending | null>(null);
  const [draft, setDraft] = useState("");
  const modelHistory = useRef<ModelMessage[]>([]);
  const nextId = useRef(1);
  const listRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let current = true;
    bridge
      .getApiKey()
      .then((value) => current && setKey(value ? { status: "ready", value } : { status: "entering", current: null }))
      .catch((error) => {
        if (!current) return;
        setKey({ status: "entering", current: null });
        setKeyError(messageOf(error));
      });
    return () => {
      current = false;
    };
  }, [bridge]);

  useEffect(() => {
    let current = true;
    bridge
      .loadChat()
      .then((saved) => {
        if (!current) return;
        onDisk.current = JSON.stringify(saved);
        setEarlier(saved);
      })
      .catch((error) => {
        if (!current) return;
        setStorageError(`${messageOf(error)}. It will be replaced when this conversation is next saved.`);
        unreadableOnDisk.current = true;
        onDisk.current = JSON.stringify([]);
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
  const onDisk = useRef<string | null>(null);
  const unreadableOnDisk = useRef(false);
  const writeAskedBeforeLoaded = useRef(false);
  const loaded = earlier !== null;
  const earlierOnScreen = earlier !== null && earlier.length > 0;
  const writesStarted = useRef(0);
  const latestWriteAnswered = useRef(0);
  const [latestWriteOutcome, setLatestWriteOutcome] = useState<ChatSaved | null>(null);
  const waitingForFirstSave = isWaitingForFirstSave(latestWriteOutcome, conversation);
  useEffect(() => onWaitingForFirstSave(waitingForFirstSave), [onWaitingForFirstSave, waitingForFirstSave]);

  async function write(): Promise<WhyNotSaved> {
    const when = whenToWrite(loaded, unreadableOnDisk.current, conversation.length);
    if (when === "onceLoaded") writeAskedBeforeLoaded.current = true;
    if (when !== "now") return null;
    const thisWrite = ++writesStarted.current;
    try {
      const outcome = await bridge.saveChat(conversation);
      if (outcome === "written") {
        onDisk.current = conversationText;
        unreadableOnDisk.current = false;
      }
      if (thisWrite > latestWriteAnswered.current) {
        latestWriteAnswered.current = thisWrite;
        setLatestWriteOutcome(outcome);
      }
      setStorageError(null);
      return null;
    } catch (error) {
      onDisk.current = conversationText;
      const why = messageOf(error);
      setStorageError(why);
      return why;
    }
  }
  const latestWrite = useRef(write);
  latestWrite.current = write;
  const inFlight = useRef<Reply | null>(null);
  const shownOfReply = useRef("");
  const stop = () => inFlight.current?.stop();
  useImperativeHandle(ref, () => ({ save: () => latestWrite.current(), stop }), []);
  useEffect(function stopTheReplyWhenThePanelGoes() {
    return () => inFlight.current?.stop();
  }, []);

  useEffect(function keepTheSavedConversationCurrent() {
    if (!loaded) return;
    if (conversationText !== onDisk.current || writeAskedBeforeLoaded.current) {
      writeAskedBeforeLoaded.current = false;
      latestWrite.current();
    }
  }, [loaded, conversationText]);

  function clear() {
    setEarlier([]);
    setEntries([]);
    modelHistory.current = [];
    writtenThisAnswer.current = null;
    appliedThisAnswer.current = [];
    setStorageError(null);
    setConfirmingClear(false);
  }

  const apiKey = key.status === "ready" ? key.value : null;
  const provider = useMemo(() => (apiKey ? createProvider(apiKey) : null), [apiKey, createProvider]);
  const writtenThisAnswer = useRef<ProposalLink | null>(null);
  const reportProject = useRef(onProject);
  reportProject.current = onProject;
  const changeView = useRef(onView);
  changeView.current = onView;
  const openProposal = useRef(proposal);
  openProposal.current = proposal;
  const appliedThisAnswer = useRef<SettingsChange[]>([]);
  const carded = useRef(new Set<number>());
  const selectionAsked = useRef<readonly NoteRef[]>([]);
  const tools = useMemo(() => {
    const onProposed = (project: ProjectView) => {
      const opened = project.proposal;
      if (opened) writtenThisAnswer.current = { id: opened.id };
      reportProject.current(project);
    };
    const onApplied = ({ step, changes, project }: SettingsResult) => {
      appliedThisAnswer.current = [...appliedThisAnswer.current, { step, changes }];
      reportProject.current(project);
    };
    const joinable = {
      answering: () => writtenThisAnswer.current?.id ?? null,
      open: () => openProposal.current?.id ?? null,
    };
    return claudeTools({
      bridge,
      scales,
      sounds,
      proposals: joinable,
      asked: () => selectionAsked.current,
      onProposed,
      onApplied,
      onMixed: (project) => reportProject.current(project),
      onView: (change) => changeView.current(change),
      onSelected: (selected) => (selectionAsked.current = selected),
    });
  }, [bridge, scales, sounds]);

  const answering = pending !== null;
  const reportBusy = useRef(onBusy);
  reportBusy.current = onBusy;
  useEffect(function tellTheAppWhileAnswering() {
    reportBusy.current?.(answering);
    return () => reportBusy.current?.(false);
  }, [answering]);

  useEffect(function keepTheNewestMessageInView() {
    const list = listRef.current;
    if (list) list.scrollTop = list.scrollHeight;
  }, [entries, pending, earlier]);

  function add(from: Entry["from"], text: string) {
    const id = nextId.current++;
    const unclaimed = { written: writtenThisAnswer.current, applied: appliedThisAnswer.current };
    const { cards, left } = claimCards(from, unclaimed, carded.current);
    writtenThisAnswer.current = left.written;
    appliedThisAnswer.current = left.applied;
    if (cards.proposal) carded.current.add(cards.proposal.id);
    setEntries((all) => [...all, { id, from, text, proposal: cards.proposal, settings: cards.settings }]);
  }

  function onEvent(event: ChatEvent) {
    if (event.type === "text") shownOfReply.current += event.delta;
    else if (event.type === "restart") shownOfReply.current = "";
    setPending((now) => {
      if (!now) return now;
      if (event.type === "text") return { text: now.text + event.delta, activity: null };
      if (event.type === "restart") return { text: "", activity: null };
      return { ...now, activity: describeToolCall(event.call) };
    });
  }

  function send() {
    const question = draft.trim();
    if (!question || !provider) return;
    setDraft("");
    setConfirmingClear(false);
    const before = inFlight.current;
    before?.stop();
    if (!before) setPending({ text: "", activity: null });
    const afterStoppedReply = before?.settled ?? Promise.resolve();
    const stopper = new AbortController();
    const reply: Reply = {
      stop: () => stopper.abort(),
      settled: afterStoppedReply.then(() => answer(question, provider, stopper.signal, () => inFlight.current === reply)),
    };
    inFlight.current = reply;
  }

  async function answer(question: string, provider: ModelProvider, signal: AbortSignal, stillLatest: () => boolean) {
    writtenThisAnswer.current = null;
    appliedThisAnswer.current = [];
    selectionAsked.current = [...selection];
    add("user", question);
    shownOfReply.current = "";
    setPending({ text: "", activity: null });
    try {
      const told = await bridge.chatContext([...selectionAsked.current], showing);
      const context = questionContext({ told, grid, inView, earlierOnScreen });
      const setup = { provider, tools, system: SYSTEM_PROMPT };
      const result = await ask(setup, modelHistory.current, withContext(context, question), onEvent, signal);
      modelHistory.current = result.history;
      for (const said of outcomeSaid(result.outcome, shownOfReply.current)) add(said.from, said.text);
    } catch (error) {
      const failure = failureSaid(error);
      add("notice", failure.notice);
      if (failure.askForAnotherKey) setKey({ status: "entering", current: null });
    } finally {
      if (stillLatest()) {
        inFlight.current = null;
        setPending(null);
      }
    }
  }

  async function saveKey() {
    const value = keyDraft.trim();
    if (!value) return;
    try {
      await bridge.setApiKey(value);
      setKeyDraft("");
      setKeyError(null);
      setKey({ status: "ready", value });
    } catch (error) {
      setKeyError(messageOf(error));
    }
  }

  function keepKey(current: string) {
    setKeyDraft("");
    setKeyError(null);
    setKey({ status: "ready", value: current });
  }

  function changeKey() {
    if (key.status === "ready") setKey({ status: "entering", current: key.value });
  }

  function stopAndReturnToTheBox() {
    stop();
    inputRef.current?.focus();
  }

  const panel: PanelState = {
    answering,
    confirmingClear,
    conversationLength: conversation.length,
    keyReady: key.status === "ready",
  };
  const answers: ProposalAnswers = { onAccept, onReject, onHear, onSelect: onSelectVariation };
  const runDraftKey: Record<DraftKeyAction, (box: HTMLTextAreaElement) => void> = {
    send: () => send(),
    acceptProposal: () => onAccept(),
    nothingToSend: nothing,
    stopClaude: () => stop(),
    rejectProposal: () => onReject(),
    leaveBox: (box) => box.blur(),
    none: nothing,
  };

  const settingsCard = (change: SettingsChange) => (
    <SettingsCard
      key={change.step}
      change={change}
      standing={standingOf(change.step, doneSteps, redoStep)}
      onUndo={() => onUndoStep(change.step)}
    />
  );

  return (
    <aside className="chat" aria-label="Chat">
      <ChatHeader
        canClear={canClear(panel)}
        keyReady={panel.keyReady}
        answering={answering}
        onClear={() => setConfirmingClear(true)}
        onChangeKey={changeKey}
      />

      {confirmingClear && <ClearConfirm answering={answering} onClear={clear} onCancel={() => setConfirmingClear(false)} />}

      <div className="chat-messages" ref={listRef}>
        {storageError && (
          <p role="alert" className="chat-entry from-notice">
            {storageError}
          </p>
        )}
        <EarlierConversation earlier={earlier} />
        {earlierOnScreen && <EarlierDivider />}
        {showsEmptyHint(panel) && <EmptyHint />}
        {entries.map((entry) => (
          <CurrentEntry
            key={entry.id}
            entry={entry}
            open={proposal}
            accepted={accepted}
            answers={answers}
            settingsCard={settingsCard}
          />
        ))}
        {proposal && !pending && hasNoCard(proposal, entries) && <StillOpen proposal={proposal} answers={answers} />}
        {pending && (
          <LiveReply text={pending.text} activity={pending.activity}>
            {proposal && writtenButNotCarded(proposal, writtenThisAnswer.current, carded.current) && (
              <ProposalCard open={proposal} accepted={undefined} {...answers} />
            )}
            {appliedThisAnswer.current.map(settingsCard)}
          </LiveReply>
        )}
      </div>

      {key.status === "entering" && (
        <KeyForm
          inputRef={inputRef as RefObject<HTMLInputElement | null>}
          keyDraft={keyDraft}
          keyError={keyError}
          current={key.current}
          onDraft={setKeyDraft}
          onSave={saveKey}
          onKeep={keepKey}
        />
      )}

      {key.status === "ready" && (
        <DraftBox
          inputRef={inputRef as RefObject<HTMLTextAreaElement | null>}
          placeholder={draftPlaceholder(selection.length)}
          draft={draft}
          answering={answering}
          onDraft={setDraft}
          onKeyDown={(event) => {
            const action = draftKey(
              { key: event.key, shiftKey: event.shiftKey, repeat: event.repeat, composing: event.nativeEvent.isComposing },
              { typed: draft.trim() !== "", proposalOpen: proposal !== null, answering },
            );
            if (keepsEnterOutOfTheBox(action)) event.preventDefault();
            runDraftKey[action](event.currentTarget);
          }}
          onStop={stopAndReturnToTheBox}
        />
      )}
    </aside>
  );
}
