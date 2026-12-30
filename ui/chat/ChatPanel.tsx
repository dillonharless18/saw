import { useCallback, useEffect, useImperativeHandle, useLayoutEffect, useMemo, useRef, useState, type Ref, type RefObject } from "react";

import type { ViewChange, ViewChanged } from "../viewChange";
import {
  NOTHING_SELECTED,
  type Bridge,
  type ChatSummary,
  type Hearing,
  type KindOfChangeView,
  type OutsideWork,
  type Lyrics,
  type NotesForWords,
  type ProjectLens,
  type ProjectView,
  type ProposalView,
  type SavedChatEntry,
  type ScaleInfo,
  type Selected,
  type SetAsideView,
  type SettingsResult,
  type SoundView,
  type TrackId,
} from "../bridge";
import { gridLabel } from "../appView";
import { callsThrough, useLatest } from "../useLatest";
import { notesIn } from "../selection";
import { messageOf } from "../errors";
import { useKeysBackToOpener } from "../givingKeysBack";
import { wordsOf, wordsSummary } from "../model/lyrics";
import type { ChatOnReopen } from "../model/chatOnReopen";
import type { Checked } from "../model/toolRequests";
import { ask, createInbox, userMessageOf, whenStopped, type ChatEvent, type Inbox } from "../model/chat";
import type { ModelMessage, ModelProvider, Picture, UserMessage } from "../model/provider";
import { claudeTools, rememberTool, type FromTheApp } from "../model/tools";
import { oneTurnOf } from "../model/oneTurn";
import { chatProfile, smallJobsProfile, type CreateProvider } from "../model/askingAsKept";
import { claudeStresses, type AskClaude, type KeptStresses, type ListChecked } from "../model/wordStress/claude";
import { thenAskingTheRest } from "../model/wordStress/port";
import {
  acceptedCardOf,
  BROUGHT_BACK,
  closedCardOf,
  hasNoCard,
  type HeldCards,
  NO_ROWS_SEEN,
  NOTHING_HELD,
  outsideCardsOf,
  proposalCarriedOn,
  rowsSeen,
  standingOf,
  type AcceptedProposal,
  type Entry,
  type ProposalLink,
  type RowsSeen,
  type SettingsChange,
  whatIsKeptWithTheChat,
  withOutsideWork,
} from "./entries";
import {
  ChatHeader,
  ClearConfirm,
  DraftBox,
  EarlierDivider,
  EmptyHint,
  KeyForm,
  LiveReply,
  NewMessageButton,
  StatusLine,
  StepList,
} from "./ChatParts";
import { useFollowNewest } from "./followNewest";
import type { LyricsEditing } from "./LyricsCardView";
import { LyricsList } from "./LyricsList";
import type { StressMarkListProps } from "./StressMarkList";
import { LensList } from "./LensList";
import { lensChangesRequest, lensChangesWorded } from "../model/lensChanges";
import { lensPreview } from "../model/lensPreview";
import { lensCostWorded, lensOf, lensToSend, NO_LENS } from "../model/lenses";
import { toneToSend } from "../model/tone";
import { EarlierConversation, type KeptFromEarlier } from "./EarlierConversation";
import { NOTHING_YET, pendingAfter, type Pending } from "./liveReply";
import { nothing, type ProposalAnswers } from "./ProposalCard";
import type { BarsChoice, BarSpan } from "./someBars";
import { SettingsCard } from "./SettingsCard";
import { useQuestionCards } from "./useQuestionCards";
import { CurrentEntry, StillOpen } from "./CurrentEntry";
import { claimCards, LiveCards, type CardsAt, type SettledCardsAt } from "./cardKinds";
import { forModel, hasSomethingToSend, NOTHING_QUOTED, partsShown, sentParts, shownText, withoutPart, withQuote, type MessagePart } from "./quotes";
import { QuotedAboveTheBox, ReplyButton } from "./QuoteParts";
import { EnlargedLookPicture, PicturesAboveTheBox, useEnlargedLook } from "./PictureParts";
import type { ReadPicture } from "./readPicture";
import { windowLooked } from "./windowLook";
import { quoteInSelection, type Offered } from "./quoteSelection";
import { useDictation } from "./useDictation";
import type { RightPane } from "./rightPane";
import { useLyricsCards } from "./useLyricsCards";
import { draftKey, draftPlaceholder, keepsEnterOutOfTheBox, type DraftKeyAction } from "./draftKeys";
import { canClear, showsEmptyHint, type PanelState } from "./panelRules";
import { questionContext } from "./questionContext";
import { fallsBackToSummary, restoredHistory, restoring, TOO_LONG_TO_READ_WHOLE, whatClaudeHas } from "./restoredHistory";
import { summaryOf } from "./summariseEarlier";
import { CARRY_ON, failureSaid, outcomeSaid, type Said } from "./replyOutcome";
import { withSteps } from "./stepList";
import { useSavedConversation, type ConversationSaved } from "./savedConversation";
import { NOT_REMEMBERING, offersRemember, systemSetupFor, withContext, type Remembering } from "./systemPrompt";
import { RememberCardsView, type RememberAnswers } from "./RememberCardView";
import { useRememberCards } from "./useRememberCards";
import { ColoursCards } from "./ColoursCardView";
import { useColoursCards } from "./useColoursCards";
import { useApiKey } from "./useApiKey";
import { kitsOf, whyFacts, whyFactsText, whyQuestion, type WhyBars } from "../model/whyItWorks/whyFacts";
import { NO_PICTURES, roomFor, withoutPicture } from "./pictures";
import { SpentSummary } from "./SpentSummary";
import { NOTHING_SPENT_IN_CHAT, spentInChatAfter, tokenTotal, type CallUsage, type SpentInChat } from "../model/usage";

export type { AcceptedProposal } from "./entries";

interface Reply {
  stop(): void;
  stopped: AbortSignal;
  inbox: Inbox;
  afterStop: Asked[];
}

interface Asked {
  question: readonly MessagePart[];
  pictures: readonly Picture[];
  alreadyShown: boolean;
  facts: string;
}

const NO_FACTS = "";

const withFacts = (context: string, facts: string) => (facts === NO_FACTS ? context : `${context}\n${facts}`);

const askedAgain = (unread: readonly UserMessage[]): Asked => ({
  question: unread.flatMap((message) => sentParts(NOTHING_QUOTED, message.text)),
  pictures: unread.flatMap((message) => message.pictures ?? NO_PICTURES),
  alreadyShown: true,
  facts: NO_FACTS,
});

const askedTogether = (asked: readonly Asked[]): Asked => ({
  question: asked.flatMap((one) => one.question),
  pictures: asked.flatMap((one) => one.pictures),
  alreadyShown: false,
  facts: asked.map((one) => one.facts).filter((facts) => facts !== NO_FACTS).join("\n"),
});

function askedNext(unread: readonly UserMessage[], afterStop: readonly Asked[]): Asked | null {
  if (unread.length > 0) return askedAgain(unread);
  return afterStop.length > 0 ? askedTogether(afterStop) : null;
}

interface Asking {
  chat: ModelProvider;
  aside: ModelProvider;
}

const askingWith = (createProvider: CreateProvider, apiKey: string): Asking => ({
  chat: createProvider(apiKey, chatProfile),
  aside: createProvider(apiKey, smallJobsProfile),
});

export interface ChatHandle {
  askerAside(): AskClaude | null;
  save(): Promise<ConversationSaved>;
  stop(): void;
  stopDictation(): void;
  toggleDictation(): void;
  askWhy(bars: WhyBars): void;
}

export interface ChatPanelProps {
  ref?: Ref<ChatHandle>;
  bridge: Bridge;
  selected: Selected;
  showing: number | null;
  tracksSelected: readonly string[];
  stripSaid: string;
  grid: number;
  inView: string | null;
  onView(change: ViewChange): Promise<ViewChanged>;
  createProvider: CreateProvider;
  readPicture: ReadPicture;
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
  onSpent?(calls: readonly CallUsage[]): void;
  musicUnsaved: boolean;
  onWaitingForFirstSave(waiting: boolean): void;
  onProject(project: ProjectView): void;
  onAccept(): void;
  onReject(): void;
  onHear(side: Hearing): void;
  onPickVariation(trackId: TrackId | null, index: number): void;
  onLeaveOut?(trackId: TrackId, leftOut: boolean): void;
  onOnlyBars?(bars: BarSpan | null): void;
  barsChoice?: BarsChoice | null;
  fromTheApp: FromTheApp;
  onStressListChecked: ListChecked;
  recording: boolean;
  proposalInRoll: boolean;
  notesForWords: Checked<NotesForWords>;
  lens: ProjectLens;
  marks: StressMarkListProps;
  pane: RightPane;
  onPane(pane: RightPane): void;
}

export function ChatPanel({
  ref,
  bridge,
  selected,
  showing,
  tracksSelected,
  stripSaid,
  grid,
  inView,
  onView,
  createProvider,
  readPicture,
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
  onSpent,
  musicUnsaved,
  onWaitingForFirstSave,
  onProject,
  onAccept,
  onReject,
  onHear,
  onPickVariation,
  onLeaveOut = nothing,
  onOnlyBars,
  barsChoice = null,
  fromTheApp,
  onStressListChecked,
  recording,
  proposalInRoll,
  notesForWords,
  lens,
  marks,
  pane,
  onPane,
}: ChatPanelProps) {
  const { key, apiKey, keyDraft, keyError, setKeyDraft, saveKey, keepKey, changeKey, askForAnotherKey } = useApiKey(bridge);
  const [entries, setEntries] = useState<Entry[]>([]);
  const [broughtBack, setBroughtBack] = useState<ReadonlySet<number>>(new Set());
  const [lastSeen, setLastSeen] = useState<RowsSeen>(NO_ROWS_SEEN);
  const seen = rowsSeen(lastSeen, proposal, setAside);
  if (seen !== lastSeen) setLastSeen(seen);
  const [confirmingClear, setConfirmingClear] = useState(false);
  const clearQuestion = useKeysBackToOpener(() => setConfirmingClear(false));
  const look = useEnlargedLook();
  const [spentInChat, setSpentInChat] = useState<SpentInChat>(NOTHING_SPENT_IN_CHAT);
  const [pending, setPending] = useState<Pending | null>(null);
  const [draft, setDraft] = useState("");
  const [quoted, setQuoted] = useState<readonly MessagePart[]>(NOTHING_QUOTED);
  const [pictures, setPictures] = useState<readonly Picture[]>(NO_PICTURES);
  const [pictureNotice, setPictureNotice] = useState<string | null>(null);
  const picturesNow = useRef(pictures);
  picturesNow.current = pictures;
  const picturesSent = useRef<readonly Picture[]>(NO_PICTURES);
  const [offered, setOffered] = useState<Offered | null>(null);
  const dictation = useDictation({ bridge, draft, setDraft, inputRef });
  const questionCards = useQuestionCards();
  const rememberCards = useRememberCards(bridge);
  const coloursCards = useColoursCards(bridge);
  const modelHistory = useRef<ModelMessage[]>([]);
  const nextId = useRef(1);
  const listRef = useRef<HTMLDivElement>(null);

  const { earlier, summary, onReopen, earlierOnScreen, storageError, conversationLength, whenLoaded, save, forget, keepSummary, lyrics, changeLyrics } = useSavedConversation({
    bridge,
    entries,
    accepted,
    doneSteps,
    keptKey: whatIsKeptWithTheChat(proposal, setAside),
    musicUnsaved,
    onWaitingForFirstSave,
  });
  const earlierNow = useRef({ earlier, summary, onReopen });
  earlierNow.current = { earlier, summary, onReopen };
  const restoredOnce = useRef(false);
  const saidTooLongToReadWhole = useRef(false);
  const carryingEarlier = useRef(false);
  const claudeHasEarlier = useMemo(() => whatClaudeHas(earlier ?? [], summary, onReopen), [earlier, summary, onReopen]);
  const inFlight = useRef<Reply | null>(null);
  const replySoFar = useRef<Pending>(NOTHING_YET);
  const stop = () => inFlight.current?.stop();
  useImperativeHandle(ref, (): ChatHandle => ({ askerAside, save, stop, stopDictation: dictation.stop, toggleDictation: dictation.toggle, askWhy: (bars) => latestAskWhy.current(bars) }), []);
  useEffect(function stopTheReplyWhenThePanelGoes() {
    return () => inFlight.current?.stop();
  }, []);

  function clear() {
    forget();
    setEntries([]);
    setSpentInChat(NOTHING_SPENT_IN_CHAT);
    modelHistory.current = [];
    picturesSent.current = NO_PICTURES;
    heldThisAnswer.current = NOTHING_HELD;
    questionCards.leave([]);
    setConfirmingClear(false);
    look.forget();
    setQuoted(NOTHING_QUOTED);
    setOffered(null);
    jumpToNewest();
  }

  const asking = useMemo(() => (apiKey ? askingWith(createProvider, apiKey) : null), [apiKey, createProvider]);
  const askingNow = useRef(asking);
  askingNow.current = asking;
  const heldThisAnswer = useRef<HeldCards>(NOTHING_HELD);
  const hold = (more: (now: HeldCards) => Partial<HeldCards>) => {
    heldThisAnswer.current = { ...heldThisAnswer.current, ...more(heldThisAnswer.current) };
  };
  const reportProject = useLatest(onProject);
  const changeView = useLatest(onView);
  const onEventNow = useLatest(onEvent);
  const askClaudeAside: AskClaude = useCallback(async (request) => {
    const now = askingNow.current?.aside;
    return now ? oneTurnOf(now, request, (event) => onEventNow.current(event), inFlight.current?.stopped) : null;
  }, [onEventNow]);
  const askOutsideAnyReply: AskClaude = useCallback(async (request) => {
    const now = askingNow.current?.aside;
    return now ? oneTurnOf(now, request, (event) => onEventNow.current(event)) : null;
  }, [onEventNow]);
  const askerAside = (): AskClaude | null => (askingNow.current === null ? null : askOutsideAnyReply);
  const latestFromTheApp = useLatest(fromTheApp);
  const stressListChecked = useLatest(onStressListChecked);
  const openProposal = useLatest(proposal);
  const lyricsCards = useLyricsCards(lyrics, changeLyrics, bridge, () => onPane("chat"));
  const carded = useRef(new Set<number>());
  const selectedAsked = useRef<Selected>(NOTHING_SELECTED);
  const gridNow = useLatest(grid);
  const lensNow = useLatest(lens);
  const tools = useMemo(() => {
    const onProposed = (project: ProjectView) => {
      const opened = project.proposal;
      if (opened) hold(() => ({ proposal: { id: opened.id } }));
      reportProject.current(project);
    };
    const onApplied = ({ step, changes, project }: SettingsResult) => {
      hold((now) => ({ settings: [...now.settings, { step, changes }] }));
      reportProject.current(project);
    };
    const joinable = {
      answering: () => heldThisAnswer.current.proposal?.id ?? null,
      open: () => openProposal.current?.id ?? null,
    };
    const keptStresses: KeptStresses = {
      read: (language) => bridge.wordStressesKept(language),
      keep: (language, stresses) => bridge.keepWordStresses(language, stresses),
    };
    const fromTheAppNow = callsThrough(latestFromTheApp);
    return claudeTools({
      ...fromTheAppNow,
      stressSource: () => thenAskingTheRest(fromTheAppNow.stressSource(), claudeStresses(askClaudeAside, keptStresses, (seen) => stressListChecked.current(seen))),
      bridge,
      scales,
      sounds,
      proposals: joinable,
      asked: () => notesIn(selectedAsked.current),
      gridTicks: () => gridNow.current,
      onProposed,
      onApplied,
      onMixed: (project) => reportProject.current(project),
      onView: async (change) => {
        const changed = await changeView.current(change);
        const { colours } = changed;
        if (colours) hold((now) => ({ coloursCards: [...now.coloursCards, coloursCards.add(colours)] }));
        return changed;
      },
      onSelected: (selected) => (selectedAsked.current = selected),
      onBroughtBack: (from, project) => {
        setBroughtBack((already) => new Set(already).add(from));
        onProposed(project);
      },
      onPicked: (project) => reportProject.current(project),
      onLensSet: (project) => reportProject.current(project),
      onMarked: (project) => reportProject.current(project),
      onLyrics: (words, by) => {
        hold((now) => ({ lyrics: [...now.lyrics, lyricsCards.addCard(words, by)] }));
      },
      lyricsKept: lyricsCards.cards,
      onMakeLyricsCurrent: lyricsCards.makeCurrent,
      onLineOffered: (offer) => hold((now) => ({ lineOffers: [...now.lineOffers, offer] })),
      askTheUser: questionCards.ask,
      onChecklist: (checklist) => hold(() => ({ checklist })),
      lookAtWindow: async () => {
        const picture = await windowLooked(await bridge.lookAtWindow(), readPicture, [...picturesSent.current, ...picturesNow.current]);
        picturesSent.current = [...picturesSent.current, picture];
        hold((now) => ({ lookedAt: [...now.lookedAt, picture] }));
        return picture;
      },
      onExported: (exported) => hold((now) => ({ exported: [...now.exported, exported] })),
    });
  }, [askClaudeAside, bridge, scales, sounds, lyricsCards.addCard, lyricsCards.cards, lyricsCards.makeCurrent, questionCards.ask, readPicture, coloursCards.add]);
  const remember = useMemo(
    () => rememberTool((fact) => hold((now) => ({ remembered: [...now.remembered, rememberCards.propose(fact)] }))),
    [rememberCards.propose],
  );

  async function rememberingNow(): Promise<Remembering> {
    if (!(await bridge.rememberingPreferences().catch(() => false))) return NOT_REMEMBERING;
    return bridge.preferences().then(
      (kept): Remembering => ({ now: "on", kept }),
      (): Remembering => ({ now: "unreadable" }),
    );
  }

  async function askWhatLensChanges(asked: ProjectLens, name: string) {
    const ask = askerAside();
    const project = latestFromTheApp.current.projectNow();
    const lens = lensOf(asked);
    onPane("chat");
    if (ask === null) return add("notice", `Claude can't be asked what ${name} would change until an API key is added.`);
    if (project === null || lens === NO_LENS) return;
    add("notice", `Asking Claude what ${name} would change in this song. Nothing will change.`);
    try {
      const context = await bridge.chatContext(selected, showing);
      const turn = await ask(lensChangesRequest(context, lens, lensPreview(project, asked)));
      if (turn === null || turn.text.trim() === "") return add("notice", `Claude didn't say what ${name} would change.`);
      add("claude", lensChangesWorded(name, turn.text));
    } catch (error: unknown) {
      add("notice", `Claude couldn't be asked what ${name} would change: ${messageOf(error)}`);
    }
  }

  function pickLens(picked: ProjectLens) {
    bridge.setLens(picked).then(
      (project) => reportProject.current(project),
      (error: unknown) => add("notice", `The lens was not changed: ${messageOf(error)}`),
    );
  }

  function setupFor(provider: ModelProvider, remembering: Remembering) {
    return { provider, tools: offersRemember(remembering) ? [...tools, remember] : tools, ...systemSetupFor(remembering) };
  }

  const answering = pending !== null;
  const reportBusy = useLatest(onBusy);
  useLayoutEffect(function tellTheAppWhileAnswering() {
    reportBusy.current?.(answering);
    return () => reportBusy.current?.(false);
  }, [answering]);

  const putOnNotes = useCallback(
    async (words: Lyrics): Promise<string | null> => {
      if ("refusal" in notesForWords) return notesForWords.refusal;
      try {
        const { project } = await bridge.putWordsOnNotes({ ...notesForWords.request, words: wordsOf(words), summary: wordsSummary(words) });
        reportProject.current(project);
        return null;
      } catch (refused) {
        return messageOf(refused);
      }
    },
    [bridge, notesForWords],
  );
  const lyricsEditing = useMemo(
    (): LyricsEditing => ({ ...lyricsCards.editing, putOnNotes, putWaits: answering }),
    [lyricsCards.editing, putOnNotes, answering],
  );

  const { newBelow, jumpToNewest } = useFollowNewest(listRef, [entries, pending, earlier]);

  function add(from: Entry["from"], text: string, { offersCarryOn = false, steps, parts, pictures }: Pick<Said, "offersCarryOn" | "steps"> & Pick<Entry, "parts" | "pictures"> = {}) {
    const id = nextId.current++;
    const unclaimed = { ...heldThisAnswer.current, questions: questionCards.unclaimed() };
    const { cards, left } = claimCards(from, unclaimed, carded.current);
    const { questions, ...stillHeld } = left;
    heldThisAnswer.current = stillHeld;
    questionCards.leave(questions);
    if (cards.proposal) carded.current.add(cards.proposal.id);
    setEntries((all) => [...all, { id, from, text, ...cards, offersCarryOn, steps, parts, pictures }]);
  }

  function addCarded(text: string, proposal: ProposalLink) {
    carded.current.add(proposal.id);
    const id = nextId.current++;
    setEntries((all) => [...all, { id, from: "notice", text, proposal }]);
  }

  function bringBack(from: number) {
    void onBringBack(from).then((project) => {
      const opened = project?.proposal;
      if (!opened) return;
      setBroughtBack((already) => new Set(already).add(from));
      addCarded(BROUGHT_BACK, { id: opened.id });
    });
  }

  function showOutsideWork(work: OutsideWork) {
    reportProject.current(work.project);
    const { broughtBackFrom } = work;
    if (broughtBackFrom !== null) setBroughtBack((already) => new Set(already).add(broughtBackFrom));
    const cards = outsideCardsOf(work, carded.current);
    if (cards.proposal) {
      carded.current.add(cards.proposal.id);
      jumpToNewest();
    }
    const id = nextId.current++;
    setEntries((all) => [...withOutsideWork(all, cards, id)]);
  }
  const latestOutsideWork = useRef(showOutsideWork);
  latestOutsideWork.current = showOutsideWork;
  useEffect(() => bridge.onOutsideWork((work) => latestOutsideWork.current(work)), [bridge]);

  function onEvent(event: ChatEvent) {
    if (event.type === "spent") {
      const bringingBackTheEarlierChat = carryingEarlier.current;
      setSpentInChat((now) => spentInChatAfter(now, event.calls, bringingBackTheEarlierChat));
      onSpent?.(event.calls);
    }
    replySoFar.current = pendingAfter(replySoFar.current, event);
    setPending((now) => now && pendingAfter(now, event));
  }

  function send() {
    const question = sentParts(quoted, draft);
    const sentPictures = pictures;
    if ((question.length === 0 && sentPictures.length === 0) || !asking) return;
    dictation.stop();
    setDraft("");
    setQuoted(NOTHING_QUOTED);
    setPictures(NO_PICTURES);
    setPictureNotice(null);
    if (sentPictures.length === 0 && questionCards.answerWithMessage(shownText(question))) return;
    picturesSent.current = [...picturesSent.current, ...sentPictures];
    const running = inFlight.current;
    const asked: Asked = { question, pictures: sentPictures, alreadyShown: false, facts: NO_FACTS };
    if (!running) return startReply(asked, asking, false);
    if (running.stopped.aborted) return void running.afterStop.push(asked);
    questionCards.passOver();
    running.inbox.put(userMessageOf({ text: forModel(question), pictures: sentPictures }));
    showAsked(question, sentPictures);
    jumpToNewest();
  }

  function askWhy(bars: WhyBars) {
    const project = latestFromTheApp.current.projectNow();
    onPane("chat");
    if (!asking) return add("notice", "Claude can't be asked why these bars work until an API key is added.");
    if (project === null || inFlight.current) return;
    const facts = whyFactsText(whyFacts(project, bars, kitsOf(project.tracks, sounds)));
    startReply({ question: sentParts(NOTHING_QUOTED, whyQuestion(bars)), pictures: NO_PICTURES, alreadyShown: false, facts }, asking, false);
  }
  const latestAskWhy = useRef(askWhy);
  latestAskWhy.current = askWhy;

  function carryOn() {
    if (asking) startReply({ question: sentParts(NOTHING_QUOTED, CARRY_ON), pictures: NO_PICTURES, alreadyShown: false, facts: NO_FACTS }, asking, true);
  }

  async function addFiles(files: readonly File[]) {
    setPictureNotice(null);
    const reads = await Promise.all(files.map(readPicture));
    const read = reads.flatMap((one) => ("picture" in one ? [one.picture] : []));
    const room = roomFor([...picturesSent.current, ...picturesNow.current], read);
    const refused = [...reads.flatMap((one) => ("refused" in one ? [one.refused] : [])), ...(room.refused ? [room.refused] : [])];
    if (room.taken.length > 0) setPictures([...picturesNow.current, ...room.taken]);
    if (refused.length > 0) setPictureNotice(refused.join(" "));
  }

  function offerReply() {
    setOffered(quoteInSelection(document.getSelection(), listRef.current));
  }

  useEffect(function takeReplyAwayWhenTheSelectionGoes() {
    const stillSelected = () => setOffered((now) => (now && quoteInSelection(document.getSelection(), listRef.current) ? now : null));
    const gone = () => setOffered(null);
    document.addEventListener("selectionchange", stillSelected);
    window.addEventListener("resize", gone);
    return () => {
      document.removeEventListener("selectionchange", stillSelected);
      window.removeEventListener("resize", gone);
    };
  }, []);

  function replyToOffered() {
    if (!offered) return;
    setQuoted(withQuote(quoted, draft, offered.quote));
    setDraft("");
    setOffered(null);
    document.getSelection()?.removeAllRanges();
    inputRef.current?.focus();
  }

  function startReply(asked: Asked, asking: Asking, carriesOn: boolean) {
    setConfirmingClear(false);
    jumpToNewest();
    setPending(NOTHING_YET);
    const stopper = new AbortController();
    const reply: Reply = { stop: () => stopper.abort(), stopped: stopper.signal, inbox: createInbox(), afterStop: [] };
    inFlight.current = reply;
    void answer(asked, asking, reply, carriesOn);
  }
  const startLatestReply = useRef(startReply);
  startLatestReply.current = startReply;

  function showAsked(question: readonly MessagePart[], pictures: readonly Picture[]) {
    add("user", shownText(question), { parts: partsShown(question), pictures: pictures.length > 0 ? pictures : undefined });
  }

  async function answer(
    { question, pictures, alreadyShown, facts }: Asked,
    asking: Asking,
    { stopped: signal, inbox, afterStop }: Reply,
    carriesOn: boolean,
  ) {
    let unread: readonly UserMessage[] = [];
    heldThisAnswer.current = { ...NOTHING_HELD, proposal: proposalCarriedOn(carriesOn, openProposal.current) };
    questionCards.leave([]);
    selectedAsked.current = selected;
    if (!alreadyShown) showAsked(question, pictures);
    replySoFar.current = NOTHING_YET;
    setPending(NOTHING_YET);
    try {
      await Promise.race([whenLoaded(), whenStopped(signal)]);
      const context = withFacts(await contextNow(), facts);
      const setup = setupFor(asking.chat, await rememberingNow());
      const history = await historyWithTheEarlierConversation(asking.aside, signal);
      const result = await ask(setup, history, { text: withContext(context, forModel(question), blocksToSend(history)), pictures }, onEvent, signal, inbox);
      modelHistory.current = result.history;
      unread = result.unread;
      const { text, steps } = replySoFar.current;
      for (const said of withSteps(outcomeSaid(result.outcome, text), steps)) add(said.from, said.text, said);
    } catch (error) {
      const failure = failureSaid(error);
      for (const said of withSteps([{ from: "notice", text: failure.notice }], replySoFar.current.steps)) add(said.from, said.text, said);
      if (failure.askForAnotherKey) askForAnotherKey();
    } finally {
      carryingEarlier.current = false;
      inFlight.current = null;
      setPending(null);
      const next = askedNext(unread, afterStop);
      if (next) startLatestReply.current(next, askingNow.current ?? asking, false);
    }
  }

  async function contextNow(): Promise<string> {
    const told = await bridge.chatContext(selectedAsked.current, showing);
    return questionContext({ told, grid: gridLabel(grid), inView, lyrics: lyricsCards.cards(), tracksSelected, strip: stripSaid });
  }

  function blocksToSend(history: readonly ModelMessage[]): string {
    const whole = latestFromTheApp.current.projectNow();
    const tone = toneToSend(history, whole?.tone ?? null, whole?.tempoBpm ?? 0);
    return [lensToSend(history, lensOf(lensNow.current)), tone].filter((block) => block !== "").join("\n\n");
  }

  async function historyWithTheEarlierConversation(summariser: ModelProvider, signal: AbortSignal): Promise<ModelMessage[]> {
    if (restoredOnce.current) return modelHistory.current;
    const { earlier: saved, summary: kept, onReopen: choice } = earlierNow.current;
    const restored = await earlierHistory(summariser, saved ?? [], kept, choice, signal);
    if (restored === null) return modelHistory.current;
    restoredOnce.current = true;
    carryingEarlier.current = restored.length > 0;
    modelHistory.current = [...restored, ...modelHistory.current];
    return modelHistory.current;
  }

  async function earlierHistory(
    summariser: ModelProvider,
    saved: SavedChatEntry[],
    kept: ChatSummary | null,
    choice: ChatOnReopen,
    signal: AbortSignal,
  ): Promise<ModelMessage[] | null> {
    if (fallsBackToSummary(saved, choice) && !saidTooLongToReadWhole.current) {
      saidTooLongToReadWhole.current = true;
      add("notice", TOO_LONG_TO_READ_WHOLE);
    }
    const plan = restoring(saved, kept, choice);
    if (plan.now === "ready") return plan.history;
    carryingEarlier.current = true;
    try {
      const made = await summaryOf(summariser, plan, onEvent, signal);
      keepSummary(made);
      return restoredHistory(saved, made);
    } catch (error) {
      if (signal.aborted) return null;
      throw error;
    }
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
  const answers: ProposalAnswers = { onAccept, onReject, onHear, onPick: onPickVariation, onLeaveOut, onOnlyBars, barsChoice };
  const runDraftKey: Record<DraftKeyAction, (box: HTMLTextAreaElement) => void> = {
    stopDictation: () => dictation.stop(),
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
  const closedCard = (id: number) => closedCardOf(id, keptFromEarlier);

  const rememberAnswers: RememberAnswers = { onAccept: rememberCards.accept, onReject: rememberCards.reject };
  const showInFinder = (path: string) => void bridge.showInFinder(path).catch(() => undefined);
  const rememberCardsOf = (ids: readonly number[] | undefined) => <RememberCardsView ids={ids} cards={rememberCards.cards} answers={rememberAnswers} />;
  const coloursCardsOf = (ids: readonly number[] | undefined) => <ColoursCards ids={ids} shown={coloursCards} />;

  const settingsCard = (changes: readonly SettingsChange[]) => (
    <SettingsCard
      steps={changes.map(({ step, changes: lines }) => ({
        key: step,
        lines,
        standing: standingOf(step, doneSteps, redoStep),
        onUndo: () => onUndoStep(step),
      }))}
    />
  );

  const cardsAt: CardsAt = {
    kinds: kindsOfChange,
    open: proposal,
    answers,
    inRoll: proposalInRoll,
    lyrics,
    settingsCard,
    rememberCards: rememberCardsOf,
    coloursCards: coloursCardsOf,
    onShowInFinder: showInFinder,
    look,
  };
  const settledCardsAt: SettledCardsAt = {
    ...cardsAt,
    acceptedCard,
    closedCard,
    onBringBack: bringBack,
    lyricsEditing,
    stillWriting: answering,
  };

  return (
    <aside className="chat" aria-label="Chat">
      <ChatHeader
        canClear={canClear(panel)}
        keyReady={panel.keyReady}
        answering={answering}
        moreButton={clearQuestion.opener}
        onClear={() => setConfirmingClear(true)}
        onChangeKey={changeKey}
      />

      {confirmingClear && <ClearConfirm answering={answering} onClear={clear} onCancel={clearQuestion.dismiss} />}

      {pane === "lyrics" && <LyricsList lyrics={lyrics} actions={lyricsCards.listActions} editing={lyricsEditing} marks={marks} />}
      {pane === "lens" && <LensList bridge={bridge} picked={lens} projectNow={() => latestFromTheApp.current.projectNow()} onAskClaude={(asked, name) => void askWhatLensChanges(asked, name)} onPick={pickLens} onClose={() => onPane("chat")} />}
      <div className="chat-messages" ref={listRef} hidden={pane !== "chat"} onMouseUp={offerReply} onKeyUp={offerReply} onScroll={() => setOffered(null)}>
        {storageError && (
          <p role="alert" className="chat-entry from-notice">
            {storageError}
          </p>
        )}
        <EarlierConversation earlier={earlier} kinds={kindsOfChange} kept={keptFromEarlier} lyrics={lyrics} editing={lyricsEditing} />
        {earlierOnScreen && <EarlierDivider claudeHas={claudeHasEarlier} />}
        {showsEmptyHint(panel) && <EmptyHint />}
        {entries.map((entry) => (
          <CurrentEntry key={entry.id} entry={entry} cardsAt={settledCardsAt} onCarryOn={!answering && entry === entries.at(-1) ? carryOn : null} />
        ))}
        {proposal && !pending && hasNoCard(proposal, entries) && <StillOpen kinds={kindsOfChange} proposal={proposal} answers={answers} inRoll={proposalInRoll} />}
        {pending && (
          <LiveReply text={pending.text}>
            <LiveCards held={{ ...heldThisAnswer.current, questions: questionCards.asked }} at={{ ...cardsAt, carded: carded.current, onAnswer: questionCards.answer }} />
            <StepList steps={pending.steps} />
          </LiveReply>
        )}
        {pending && <StatusLine status={pending.status} />}
        {newBelow && <NewMessageButton onClick={jumpToNewest} />}
      </div>
      <EnlargedLookPicture look={look} />

      {tokenTotal(spentInChat.spent.tokens) > 0 && (
        <SpentSummary label="This chat" name="What this chat cost" spent={spentInChat.spent} className="chat-spent" restored={spentInChat.restored} lensCost={lensCostWorded(lensOf(lens))} />
      )}

      {key.status === "ready" && pane === "chat" && <ReplyButton offered={offered} onReply={replyToOffered} />}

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
          answersAQuestion={questionCards.waiting && pictures.length === 0}
          quoted={<QuotedAboveTheBox parts={quoted} onRemove={(place) => setQuoted(withoutPart(quoted, place))} />}
          pictures={<PicturesAboveTheBox pictures={pictures} onRemove={(place) => setPictures(withoutPicture(pictures, place))} />}
          pictureNotice={pictureNotice}
          onFiles={(files) => void addFiles(files)}
          onDraft={(typed) => {
            dictation.stop();
            setDraft(typed);
          }}
          onKeyDown={(event) => {
            const action = draftKey(
              { key: event.key, shiftKey: event.shiftKey, repeat: event.repeat, composing: event.nativeEvent.isComposing },
              { typed: hasSomethingToSend(quoted, draft) || pictures.length > 0, proposalOpen: proposal !== null, answering, dictating: dictation.listening },
            );
            if (keepsEnterOutOfTheBox(action)) event.preventDefault();
            runDraftKey[action](event.currentTarget);
          }}
          onStop={stopAndReturnToTheBox}
          dictation={{ listening: dictation.listening, notice: dictation.notice, recording, onDictate: dictation.toggle }}
        />
      )}
    </aside>
  );
}
