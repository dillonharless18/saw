import { useCallback, useEffect, useImperativeHandle, useMemo, useRef, useState, type ReactNode, type Ref, type RefObject } from "react";

import type { ViewChange, ViewChanged } from "../viewChange";
import {
  NOTHING_SELECTED,
  type Bridge,
  type Hearing,
  type KindOfChangeView,
  type ProjectView,
  type ProposalView,
  type ScaleInfo,
  type Selected,
  type SetAsideView,
  type SettingsResult,
  type SoundView,
  type TrackId,
} from "../bridge";
import { notesIn } from "../selection";
import { messageOf } from "../errors";
import { ask, type ChatEvent } from "../model/chat";
import type { ModelMessage, ModelProvider } from "../model/provider";
import { claudeTools } from "../model/tools";
import {
  acceptedCardOf,
  BROUGHT_BACK,
  claimCards,
  closedCardOf,
  hasNoCard,
  NO_ROWS_SEEN,
  rowsSeen,
  standingOf,
  writtenButNotCarded,
  type AcceptedCard,
  type AcceptedProposal,
  type ClosedCard,
  type Entry,
  type ProposalLink,
  type RowsSeen,
  type SettingsChange,
  whatIsKeptWithTheChat,
} from "./entries";
import { ChatHeader, ClearConfirm, DraftBox, EarlierDivider, EmptyHint, KeyForm, LiveReply } from "./ChatParts";
import { EarlierConversation, type KeptFromEarlier } from "./EarlierConversation";
import { nothing, ProposalCard, type ProposalAnswers } from "./ProposalCard";
import { SettingsCard } from "./SettingsCard";
import { draftKey, draftPlaceholder, keepsEnterOutOfTheBox, type DraftKeyAction } from "./draftKeys";
import { canClear, showsEmptyHint, type PanelState } from "./panelRules";
import { questionContext } from "./questionContext";
import { failureSaid, outcomeSaid } from "./replyOutcome";
import { useSavedConversation, type ConversationSaved } from "./savedConversation";
import { SYSTEM_PROMPT, withContext } from "./systemPrompt";
import { describeToolCall } from "./toolActivity";

export type { AcceptedProposal } from "./entries";
export type { ConversationSaved } from "./savedConversation";

interface Pending {
  text: string;
  activity: string | null;
}

interface Reply {
  stop(): void;
  settled: Promise<void>;
}

type ApiKey = { status: "loading" } | { status: "entering"; current: string | null } | { status: "ready"; value: string };

export interface ChatHandle {
  save(): Promise<ConversationSaved>;
  stop(): void;
}

export interface ChatPanelProps {
  ref?: Ref<ChatHandle>;
  bridge: Bridge;
  selected: Selected;
  showing: number | null;
  grid: string;
  inView: string | null;
  onView(change: ViewChange): Promise<ViewChanged>;
  createProvider(apiKey: string): ModelProvider;
  scales: readonly ScaleInfo[];
  sounds: readonly SoundView[];
  kindsOfChange: readonly KindOfChangeView[];
  inputRef: RefObject<HTMLTextAreaElement | HTMLInputElement | null>;
  proposal: ProposalView | null;
  accepted: readonly AcceptedProposal[];
  setAside: readonly SetAsideView[];
  onBringBack(id: number): Promise<ProjectView | null>;
  doneSteps: readonly number[];
  redoStep: number | null;
  onUndoStep(step: number): void;
  onBusy?(busy: boolean): void;
  musicUnsaved: boolean;
  onWaitingForFirstSave(waiting: boolean): void;
  onProject(project: ProjectView): void;
  onAccept(): void;
  onReject(): void;
  onHear(side: Hearing): void;
  onPickVariation(trackId: TrackId | null, index: number): void;
}

interface CurrentEntryProps {
  kinds: readonly KindOfChangeView[];
  entry: Entry;
  open: ProposalView | null;
  acceptedCard(id: number): AcceptedCard | undefined;
  closedCard(id: number): ClosedCard;
  onBringBack(id: number): void;
  answers: ProposalAnswers;
  settingsCard(change: SettingsChange): ReactNode;
}

function CurrentEntry({ kinds, entry, open, acceptedCard, closedCard, onBringBack, answers, settingsCard }: CurrentEntryProps) {
  const { proposal } = entry;
  return (
    <div data-entry className={`chat-entry from-${entry.from}`}>
      {entry.text}
      {proposal && (
        <ProposalCard
          kinds={kinds}
          open={open?.id === proposal.id ? open : null}
          accepted={acceptedCard(proposal.id)}
          closed={closedCard(proposal.id)}
          onBringBack={() => onBringBack(proposal.id)}
          {...answers}
        />
      )}
      {entry.settings?.map(settingsCard)}
    </div>
  );
}

function StillOpen({ kinds, proposal, answers }: { kinds: readonly KindOfChangeView[]; proposal: ProposalView; answers: ProposalAnswers }) {
  return (
    <div data-entry className="chat-entry from-notice">
      This proposal is still open.
      <ProposalCard kinds={kinds} open={proposal} accepted={undefined} {...answers} />
    </div>
  );
}

export function ChatPanel({
  ref,
  bridge,
  selected,
  showing,
  grid,
  inView,
  onView,
  createProvider,
  scales,
  sounds,
  kindsOfChange,
  inputRef,
  proposal,
  accepted,
  setAside,
  onBringBack,
  doneSteps,
  redoStep,
  onUndoStep,
  onBusy,
  musicUnsaved,
  onWaitingForFirstSave,
  onProject,
  onAccept,
  onReject,
  onHear,
  onPickVariation,
}: ChatPanelProps) {
  const [key, setKey] = useState<ApiKey>({ status: "loading" });
  const [keyDraft, setKeyDraft] = useState("");
  const [keyError, setKeyError] = useState<string | null>(null);
  const [entries, setEntries] = useState<Entry[]>([]);
  const [broughtBack, setBroughtBack] = useState<ReadonlySet<number>>(new Set());
  const [lastSeen, setLastSeen] = useState<RowsSeen>(NO_ROWS_SEEN);
  const seen = rowsSeen(lastSeen, proposal, setAside);
  if (seen !== lastSeen) setLastSeen(seen);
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

  const { earlier, earlierOnScreen, storageError, conversationLength, save, forget } = useSavedConversation({
    bridge,
    entries,
    accepted,
    doneSteps,
    keptKey: whatIsKeptWithTheChat(proposal, setAside),
    musicUnsaved,
    onWaitingForFirstSave,
  });
  const inFlight = useRef<Reply | null>(null);
  const shownOfReply = useRef("");
  const stop = () => inFlight.current?.stop();
  useImperativeHandle(ref, (): ChatHandle => ({ save, stop }), []);
  useEffect(function stopTheReplyWhenThePanelGoes() {
    return () => inFlight.current?.stop();
  }, []);

  function clear() {
    forget();
    setEntries([]);
    modelHistory.current = [];
    writtenThisAnswer.current = null;
    appliedThisAnswer.current = [];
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
  const selectedAsked = useRef<Selected>(NOTHING_SELECTED);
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
      asked: () => notesIn(selectedAsked.current),
      onProposed,
      onApplied,
      onMixed: (project) => reportProject.current(project),
      onView: (change) => changeView.current(change),
      onSelected: (selected) => (selectedAsked.current = selected),
      onBroughtBack: (from, project) => {
        setBroughtBack((already) => new Set(already).add(from));
        onProposed(project);
      },
      onPicked: (project) => reportProject.current(project),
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

  function bringBack(from: number) {
    onBringBack(from).then((project) => {
      const opened = project?.proposal;
      if (!opened) return;
      setBroughtBack((already) => new Set(already).add(from));
      carded.current.add(opened.id);
      const id = nextId.current++;
      setEntries((all) => [...all, { id, from: "notice", text: BROUGHT_BACK, proposal: { id: opened.id } }]);
    });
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
    selectedAsked.current = selected;
    add("user", question);
    shownOfReply.current = "";
    setPending({ text: "", activity: null });
    try {
      const told = await bridge.chatContext(selectedAsked.current, showing);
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
    conversationLength,
    keyReady: key.status === "ready",
  };
  const answers: ProposalAnswers = { onAccept, onReject, onHear, onPick: onPickVariation };
  const runDraftKey: Record<DraftKeyAction, (box: HTMLTextAreaElement) => void> = {
    send: () => send(),
    acceptProposal: () => onAccept(),
    nothingToSend: nothing,
    stopClaude: () => stop(),
    rejectProposal: () => onReject(),
    leaveBox: (box) => box.blur(),
    none: nothing,
  };

  const latestBringBack = useRef(bringBack);
  latestBringBack.current = bringBack;
  const bringBackFromEarlier = useCallback((from: number) => latestBringBack.current(from), []);
  const keptFromEarlier: KeptFromEarlier = { setAside, broughtBack, seen, onBringBack: bringBackFromEarlier };

  const acceptedCard = (id: number) => acceptedCardOf(id, accepted, doneSteps, redoStep);
  const closedCard = (id: number) => closedCardOf(id, setAside, broughtBack, seen);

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
        <EarlierConversation earlier={earlier} kinds={kindsOfChange} kept={keptFromEarlier} />
        {earlierOnScreen && <EarlierDivider />}
        {showsEmptyHint(panel) && <EmptyHint />}
        {entries.map((entry) => (
          <CurrentEntry
            key={entry.id}
            kinds={kindsOfChange}
            entry={entry}
            open={proposal}
            acceptedCard={acceptedCard}
            closedCard={closedCard}
            onBringBack={bringBack}
            answers={answers}
            settingsCard={settingsCard}
          />
        ))}
        {proposal && !pending && hasNoCard(proposal, entries) && <StillOpen kinds={kindsOfChange} proposal={proposal} answers={answers} />}
        {pending && (
          <LiveReply text={pending.text} activity={pending.activity}>
            {proposal && writtenButNotCarded(proposal, writtenThisAnswer.current, carded.current) && (
              <ProposalCard kinds={kindsOfChange} open={proposal} accepted={undefined} {...answers} />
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
          placeholder={draftPlaceholder(notesIn(selected).length)}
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
