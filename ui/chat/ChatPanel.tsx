// The chat panel beside the piano roll: ask Claude about the music.
// Claude sees notes through the selection context and the read_region tool.
// Its edits (write_notes) arrive as a proposal: a card here and ghost notes
// on the roll, and nothing changes until the user accepts. Its changes to
// the project's settings (set_project) take effect at once: a card here says
// what changed and offers to undo it.
//
// The conversation is saved with the project (what was said and how each
// card ended, not what the model saw) and shown again when the project is
// reopened, above a divider. Claude does not get it back: it starts fresh.

import { memo, useEffect, useImperativeHandle, useMemo, useRef, useState, type Ref, type RefObject } from "react";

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
import { ModelError, type ModelMessage, type ModelProvider, type ToolCall } from "../model/provider";
import { claudeTools } from "../model/tools";
import { EARLIER_CONVERSATION_NOTE, SYSTEM_PROMPT, withContext } from "./systemPrompt";
import { isWaitingForFirstSave } from "./waitingForFirstSave";

interface Entry {
  id: number;
  /** A notice is the app speaking: an error, a refusal, a cut-off reply. */
  from: "user" | "claude" | "notice";
  text: string;
  /** The proposal this message produced, if it wrote notes. */
  proposal?: ProposalLink;
  /** The settings changes this message made, in order. */
  settings?: SettingsChange[];
}

/** A change Claude made to the project's settings: what changed, and the undo step it made. */
interface SettingsChange {
  step: number;
  changes: string[];
}

/** Ties a message to the proposal it produced; the proposal itself lives in the core. */
interface ProposalLink {
  id: number;
}

/** A proposal the user accepted, and which of its variations if it had several. */
export interface AcceptedProposal {
  id: number;
  variation: string | null;
  /** How many notes it added. */
  added: number;
}

/** The reply being written, and what Claude is doing if it is not writing. */
interface Pending {
  text: string;
  activity: string | null;
}

/** A reply in flight: how to stop it, and when it has settled (`over` never rejects). */
interface Reply {
  stop(): void;
  over: Promise<void>;
}

/** The API key: not read yet, being entered (`saved` is the key to fall back to on cancel), or in use. */
type ApiKey = { status: "loading" } | { status: "entering"; saved: string | null } | { status: "ready"; value: string };

/** What the app can ask of the chat panel. */
export interface ChatHandle {
  /**
   * Write the conversation into the project's folder now, whether or not it
   * has changed: the project was just saved, perhaps somewhere new. Never
   * rejects; a failure is shown in the panel, and resolves to why it failed,
   * or null.
   */
  save(): Promise<string | null>;
  /** Stop the reply Claude is writing, if there is one. */
  stop(): void;
}

export interface ChatPanelProps {
  ref?: Ref<ChatHandle>;
  bridge: Bridge;
  selection: readonly NoteRef[];
  /** The id of the track showing in the editor, which Claude is told the user is looking at; null if none is. */
  showing: number | null;
  /** The Grid step as its menu names it ("1/16"), which Claude is told with each question. */
  grid: string;
  /** The bars in view in the editor, in words ("bars 1 to 4"), which Claude is told too; null before the editor has said. */
  inView: string | null;
  /** Change the view as Claude asks (see `planView`). Rejects, in words for Claude, if it cannot be done. */
  onView(change: ViewChange): Promise<ViewChanged>;
  createProvider(apiKey: string): ModelProvider;
  /** The scales a project can be in, for Claude to choose from when it sets the key. Empty until they are known. */
  scales: readonly ScaleInfo[];
  /** The sounds a track can have, for Claude to choose from when it adds a track or changes what one plays. Empty until they are known. */
  sounds: readonly SoundView[];
  /** The question box (or the key field while a key is being entered), so the app can focus it from the keyboard. */
  inputRef: RefObject<HTMLTextAreaElement | HTMLInputElement | null>;
  /** The proposal open in the core, if any. */
  proposal: ProposalView | null;
  /** The proposals the user accepted. */
  accepted: readonly AcceptedProposal[];
  /** The steps in effect and the step a redo would bring back (from the project): what a settings card can say and offer. */
  doneSteps: readonly number[];
  redoStep: number | null;
  /** Undo exactly this step, if it is still the latest. */
  onUndoStep(step: number): void;
  /** Whether Claude is answering (and may yet call tools on the open project). */
  onBusy?(busy: boolean): void;
  onWaitingForFirstSave(waiting: boolean): void;
  /** Claude did something in the core: this is the project now (carrying a proposal, if it proposed one). */
  onProject(project: ProjectView): void;
  onAccept(): void;
  onReject(): void;
  /** Play the original or the open proposal. */
  onHear(side: Hearing): void;
  /** Pick a variation of the open proposal, counted from 0. */
  onSelectVariation(index: number): void;
}

function describeToolCall(call: ToolCall): string {
  const input = (call.input ?? {}) as Record<string, unknown>;
  if (call.name === "read_region") return `Reading bars ${input.start_bar} to ${input.end_bar}…`;
  if (call.name === "write_notes") return `Writing notes for bars ${input.start_bar} to ${input.end_bar}…`;
  if (call.name === "transform_notes") {
    return input.target === "selection"
      ? "Changing the selected notes…"
      : `Changing the notes in bars ${input.start_bar} to ${input.end_bar}…`;
  }
  if (call.name === "copy_bars") {
    const copied =
      input.from_start_bar === input.from_end_bar ? `bar ${input.from_start_bar}` : `bars ${input.from_start_bar} to ${input.from_end_bar}`;
    return `Copying ${copied} to bar ${input.to_start_bar}${input.times === 1 ? "" : `, ${input.times} times`}…`;
  }
  if (call.name === "set_project") return "Changing the project…";
  if (call.name === "change_track") return "Changing the tracks…";
  if (call.name === "mix_track") return `Setting how ${input.track} is heard…`;
  if (call.name === "set_view" || call.name === "set_notes_behind") return "Changing the view…";
  return `Using ${call.name}…`;
}

const plural = (count: number) => `${count} ${count === 1 ? "note" : "notes"}`;

interface ProposalCardProps {
  /** The proposal itself while it is the open one; null once it is decided or overtaken. */
  open: ProposalView | null;
  /** How it was accepted, if it was. */
  accepted: Omit<AcceptedProposal, "id"> | undefined;
  /** From an earlier session: it says how it ended and offers nothing. */
  past?: boolean;
  onAccept(): void;
  onReject(): void;
  onHear(side: Hearing): void;
  onSelect(index: number): void;
}

const SIDES: { side: Hearing; label: string }[] = [
  { side: "original", label: "Original" },
  { side: "proposal", label: "Proposal" },
];

/** A tab's text: its number (the key that picks it) and its label, unless the label is just that number. */
function tabText(index: number, label: string): string {
  const key = String(index + 1);
  return label === key ? key : `${key} ${label}`;
}

function ProposalCard({ open, accepted, past = false, onAccept, onReject, onHear, onSelect }: ProposalCardProps) {
  const state = open ? "open" : accepted ? "accepted" : "discarded";
  return (
    <div role="group" aria-label="Proposed change" className={`proposal-card is-${state}`}>
      {open ? (
        <p>
          <strong>Proposed change:</strong> {plural(open.variations[open.selected].added)} in place of{" "}
          {open.variations[open.selected].removed}
          {/* Which tracks is for the track list to say; here, that it is more than one. */}
          {open.parts.length > 1 ? `, on ${open.parts.length} tracks` : ""}.
        </p>
      ) : (
        <p>
          <strong>Proposed change</strong>
        </p>
      )}
      {open && (
        <>
          {open.variations.length > 1 && (
            <div className="proposal-tabs" role="tablist" aria-label="Variations">
              {open.variations.map((variation, index) => (
                <button
                  key={variation.label}
                  type="button"
                  role="tab"
                  aria-selected={index === open.selected}
                  className={index === open.selected ? "is-chosen" : undefined}
                  onClick={() => onSelect(index)}
                >
                  {tabText(index, variation.label)}
                </button>
              ))}
            </div>
          )}
          <div className="proposal-hearing" role="group" aria-label="Hear">
            <span className="muted small">Hear</span>
            {SIDES.map(({ side, label }) => (
              <button
                key={side}
                type="button"
                className={side === open.hearing ? "is-chosen" : undefined}
                aria-pressed={side === open.hearing}
                onClick={() => onHear(side)}
              >
                {label}
              </button>
            ))}
          </div>
          <div className="proposal-actions">
            <button type="button" className="primary" onClick={onAccept}>
              Accept
            </button>
            <button type="button" onClick={onReject}>
              Reject
            </button>
          </div>
          <p className="muted small">
            Enter accepts · Esc rejects · A switches what plays
            {open.variations.length > 1 && ` · 1–${open.variations.length} pick a variation`} (keys work outside this
            chat box)
          </p>
        </>
      )}
      {accepted && (
        <p className="muted small">
          Accepted{accepted.variation !== null && ` variation “${accepted.variation}”`}: {plural(accepted.added)}{" "}
          written{!past && " · ⌘Z undoes it"}
        </p>
      )}
      {state === "discarded" && <p className="muted small">Discarded</p>}
    </div>
  );
}

interface SettingsCardProps {
  change: Pick<SettingsChange, "changes">;
  /**
   * Where its step stands: "latest" is in effect with nothing done since (it
   * can be undone from here); "buried" is in effect under later steps;
   * "undone" can still be redone; "gone" was undone and can no longer be.
   */
  standing: "latest" | "buried" | "undone" | "gone";
  onUndo(): void;
}

/** What Claude changed in the project's settings. It has already happened; the card can take it back. */
function SettingsCard({ change, standing, onUndo }: SettingsCardProps) {
  const inEffect = standing === "latest" || standing === "buried";
  return (
    <div role="group" aria-label="Project changed" className={`settings-card${inEffect ? "" : " is-undone"}`}>
      <p>
        <strong>Project changed</strong>
      </p>
      <ul>
        {change.changes.map((line, index) => (
          <li key={index}>{line}</li>
        ))}
      </ul>
      {standing === "latest" && (
        <div className="proposal-actions">
          <button type="button" onClick={onUndo}>
            Undo
          </button>
        </div>
      )}
      {standing === "undone" && <p className="muted small">Undone · ⇧⌘Z brings it back</p>}
      {standing === "gone" && <p className="muted small">Undone</p>}
    </div>
  );
}

const nothing = () => {};

/** Said under a reply the user stopped. */
const STOPPED_NOTICE = "You stopped this reply.";

/** An entry from an earlier session: what was said, and its cards as they ended. */
function EarlierEntry({ entry }: { entry: SavedChatEntry }) {
  const { proposal } = entry;
  return (
    <div data-entry className={`chat-entry from-${entry.from} is-earlier`}>
      {entry.text}
      {proposal && (
        <ProposalCard
          past
          open={null}
          accepted={proposal.outcome === "accepted" ? proposal : undefined}
          onAccept={nothing}
          onReject={nothing}
          onHear={nothing}
          onSelect={nothing}
        />
      )}
      {entry.settings?.map((change, index) => (
        // In effect, as far as anyone knows, or undone for good: either way there is no step left to undo.
        <SettingsCard key={index} change={change} standing={change.undone ? "gone" : "buried"} onUndo={nothing} />
      ))}
    </div>
  );
}

const EarlierConversation = memo(function EarlierConversation({ earlier }: { earlier: SavedChatEntry[] | null }) {
  return earlier?.map((entry, index) => <EarlierEntry key={index} entry={entry} />);
});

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
  // The conversation saved with the project in earlier sessions, or null until it has been read.
  const [earlier, setEarlier] = useState<SavedChatEntry[] | null>(null);
  // Why the conversation could not be read or saved, if it could not.
  const [storageError, setStorageError] = useState<string | null>(null);
  const [confirmingClear, setConfirmingClear] = useState(false);
  const [pending, setPending] = useState<Pending | null>(null);
  const [draft, setDraft] = useState("");
  // The conversation as the model sees it (context, tool calls and all).
  const history = useRef<ModelMessage[]>([]);
  const nextId = useRef(1);
  const listRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let current = true;
    bridge
      .getApiKey()
      .then((value) => current && setKey(value ? { status: "ready", value } : { status: "entering", saved: null }))
      .catch((error) => {
        if (!current) return;
        setKey({ status: "entering", saved: null });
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
        // What is on disk is what was just read: nothing to write until it changes.
        onDisk.current = JSON.stringify(saved);
        setEarlier(saved);
      })
      .catch((error) => {
        if (!current) return;
        setStorageError(`${messageOf(error)}. It will be replaced when this conversation is next saved.`);
        // Not written over just for being unreadable: only once there is something new to save.
        unreadable.current = true;
        onDisk.current = JSON.stringify([]);
        setEarlier([]);
      });
    return () => {
      current = false;
    };
  }, [bridge]);

  // The whole conversation as it is saved: the earlier sessions, then this
  // one, each card as it stands now.
  const conversation = useMemo(
    (): SavedChatEntry[] => [
      ...(earlier ?? []),
      ...entries.map((entry): SavedChatEntry => {
        const saved: SavedChatEntry = { from: entry.from, text: entry.text };
        if (entry.proposal) {
          const accepting = accepted.find((a) => a.id === entry.proposal?.id);
          // One still open is not saved with the project, so it will be gone: discarded.
          saved.proposal = accepting
            ? { outcome: "accepted", variation: accepting.variation, added: accepting.added }
            : { outcome: "discarded" };
        }
        if (entry.settings) {
          saved.settings = entry.settings.map(({ step, changes }) => ({ changes, undone: !doneSteps.includes(step) }));
        }
        return saved;
      }),
    ],
    [earlier, entries, accepted, doneSteps],
  );
  const conversationText = useMemo(() => JSON.stringify(conversation), [conversation]);
  // The conversation as it was last read from or written to the project's folder; null if it never was.
  const onDisk = useRef<string | null>(null);
  // Whether the saved conversation could not be read: it is then left alone until there is something to put in its place.
  const unreadable = useRef(false);
  // Whether the app asked for a write before the saved conversation had been read.
  const writeOnceLoaded = useRef(false);
  const loaded = earlier !== null;
  const writesStarted = useRef(0);
  const latestWriteAnswered = useRef(0);
  const [latestWriteOutcome, setLatestWriteOutcome] = useState<ChatSaved | null>(null);
  const waitingForFirstSave = isWaitingForFirstSave(latestWriteOutcome, conversation);
  useEffect(() => onWaitingForFirstSave(waitingForFirstSave), [onWaitingForFirstSave, waitingForFirstSave]);

  /** Write the conversation into the project's folder, if it has one. */
  async function write(): Promise<string | null> {
    // Never over a saved conversation that has not been read yet, or that could not be and has nothing to replace it.
    if (!loaded) {
      writeOnceLoaded.current = true;
      return null;
    }
    if (unreadable.current && conversation.length === 0) return null;
    const thisWrite = ++writesStarted.current;
    try {
      const outcome = await bridge.saveChat(conversation);
      if (outcome === "written") {
        onDisk.current = conversationText;
        unreadable.current = false;
      }
      if (thisWrite > latestWriteAnswered.current) {
        latestWriteAnswered.current = thisWrite;
        setLatestWriteOutcome(outcome);
      }
      setStorageError(null);
      return null;
    } catch (error) {
      // Not tried again until the conversation changes, so one failure is said once.
      onDisk.current = conversationText;
      const why = messageOf(error);
      setStorageError(why);
      return why;
    }
  }
  const latestWrite = useRef(write);
  latestWrite.current = write;
  const inFlight = useRef<Reply | null>(null);
  // What is on screen of the reply being written, for when it is stopped.
  const shown = useRef("");
  const stop = () => inFlight.current?.stop();
  useImperativeHandle(ref, () => ({ save: () => latestWrite.current(), stop }), []);
  // A reply is not left running for a panel that has gone.
  useEffect(() => () => inFlight.current?.stop(), []);

  // Keep the saved conversation up to date, once the earlier one has been read.
  useEffect(() => {
    if (!loaded) return;
    if (conversationText !== onDisk.current || writeOnceLoaded.current) {
      writeOnceLoaded.current = false;
      latestWrite.current();
    }
  }, [loaded, conversationText]);

  /** Wipe the conversation: here, for Claude, and (through the effect above) in the project's folder. */
  function clear() {
    setEarlier([]);
    setEntries([]);
    history.current = [];
    written.current = null;
    applied.current = [];
    setStorageError(null);
    setConfirmingClear(false);
  }

  const apiKey = key.status === "ready" ? key.value : null;
  const provider = useMemo(() => (apiKey ? createProvider(apiKey) : null), [apiKey, createProvider]);
  // The proposal Claude wrote while answering the current question, to hang on its reply.
  const written = useRef<ProposalLink | null>(null);
  const reportProject = useRef(onProject);
  reportProject.current = onProject;
  // The app's way of changing the view as it now stands: the tools are made once and call the latest.
  const changeView = useRef(onView);
  changeView.current = onView;
  const openProposal = useRef(proposal);
  openProposal.current = proposal;
  // The settings changes Claude made while answering the current question, to hang on its reply.
  const applied = useRef<SettingsChange[]>([]);
  // Proposals that already have a card, so one that is added to later keeps its one card.
  const carded = useRef(new Set<number>());
  // The notes that were selected when the current question was asked: what its context described,
  // and so what "the selection" means to Claude until it has answered.
  const asked = useRef<readonly NoteRef[]>([]);
  const tools = useMemo(() => {
    /** Claude proposed a change to the notes: note it for the reply's card, and show it. */
    const onProposed = (project: ProjectView) => {
      const opened = project.proposal;
      if (opened) written.current = { id: opened.id };
      reportProject.current(project);
    };
    /** Claude changed the project at once (its settings, or its tracks): note it for the reply's card, and show it. */
    const onApplied = ({ step, changes, project }: SettingsResult) => {
      applied.current = [...applied.current, { step, changes }];
      reportProject.current(project);
    };
    /** The proposals a write or a copy could join: this answer's, and the one open from before. */
    const joinable = {
      answering: () => written.current?.id ?? null,
      open: () => openProposal.current?.id ?? null,
    };
    return claudeTools({
      bridge,
      scales,
      sounds,
      proposals: joinable,
      asked: () => asked.current,
      onProposed,
      onApplied,
      // Not an undo step, so no card: the track list shows what was set.
      onMixed: (project) => reportProject.current(project),
      onView: (change) => changeView.current(change),
      // The view: what Claude selects is then the selection its other tools act on.
      onSelected: (selected) => (asked.current = selected),
    });
  }, [bridge, scales, sounds]);

  // Tell the app while a reply is under way, and that it is over if the panel goes away.
  const busy = pending !== null;
  const reportBusy = useRef(onBusy);
  reportBusy.current = onBusy;
  useEffect(() => {
    reportBusy.current?.(busy);
    return () => reportBusy.current?.(false);
  }, [busy]);

  // Keep the newest message in view.
  useEffect(() => {
    const list = listRef.current;
    if (list) list.scrollTop = list.scrollHeight;
  }, [entries, pending, earlier]);

  /** Add a message. The first one added after Claude wrote notes carries the proposal card. */
  function add(from: Entry["from"], text: string) {
    const id = nextId.current++;
    let produced = from === "user" ? undefined : (written.current ?? undefined);
    if (produced) {
      written.current = null;
      // A proposal that was only added to already has its card, under an earlier message.
      if (carded.current.has(produced.id)) produced = undefined;
      else carded.current.add(produced.id);
    }
    // Likewise the first one added after Claude changed settings carries those cards.
    const settings = from === "user" || applied.current.length === 0 ? undefined : applied.current;
    if (settings) applied.current = [];
    setEntries((all) => [...all, { id, from, text, proposal: produced, settings }]);
  }

  function onEvent(event: ChatEvent) {
    if (event.type === "text") shown.current += event.delta;
    else if (event.type === "restart") shown.current = "";
    setPending((now) => {
      if (!now) return now;
      if (event.type === "text") return { text: now.text + event.delta, activity: null };
      if (event.type === "restart") return { text: "", activity: null };
      return { ...now, activity: describeToolCall(event.call) };
    });
  }

  /**
   * Send what is typed. It does not wait for a reply still being written:
   * that one is stopped and this message takes its place.
   */
  function send() {
    const question = draft.trim();
    if (!question || !provider) return;
    setDraft("");
    // A question asked with "Clear chat?" still up answers it: no.
    setConfirmingClear(false);
    const before = inFlight.current;
    before?.stop();
    // Claude is answering from this moment, not from when the reply starts a tick later.
    if (!before) setPending({ text: "", activity: null });
    const stopper = new AbortController();
    const reply: Reply = {
      stop: () => stopper.abort(),
      // Once the stopped reply has settled: its entries and what Claude remembers of it come first.
      over: (before?.over ?? Promise.resolve()).then(() =>
        answer(question, provider, stopper.signal, () => inFlight.current === reply),
      ),
    };
    inFlight.current = reply;
  }

  /** Ask Claude one question and show how it went. Never rejects. `latest` says whether no message has been sent since. */
  async function answer(question: string, provider: ModelProvider, signal: AbortSignal, latest: () => boolean) {
    written.current = null;
    applied.current = [];
    asked.current = [...selection];
    add("user", question);
    shown.current = "";
    setPending({ text: "", activity: null });
    try {
      const told = await bridge.chatContext([...asked.current], showing);
      // The Grid and the bars in view are the app's to know, not the core's.
      const looking = inView === null ? "" : ` Their editor has ${inView} in view.`;
      const facts = `${told.trimEnd()}\nThe user's Grid step is ${grid}.${looking}`;
      const context = earlier && earlier.length > 0 ? `${facts}\n${EARLIER_CONVERSATION_NOTE}` : facts;
      const setup = { provider, tools, system: SYSTEM_PROMPT };
      const result = await ask(setup, history.current, withContext(context, question), onEvent, signal);
      history.current = result.history;
      const { outcome } = result;
      if (outcome.status === "stopped") {
        // Everything that was on screen stays, text from before a tool call included. What Claude
        // had already proposed or changed stands; the first entry added carries its cards.
        if (shown.current) add("claude", shown.current);
        add("notice", STOPPED_NOTICE);
      } else if (outcome.status === "answered") {
        add("claude", outcome.text || "(Claude sent an empty reply.)");
      } else if (outcome.status === "truncated") {
        if (outcome.text) add("claude", outcome.text);
        add("notice", "The reply was cut off before it finished. Try asking for less at once.");
      } else if (outcome.status === "refused") {
        add("notice", "Claude declined to answer that.");
      } else {
        add("notice", "Claude kept reading without answering, so the question was stopped. Try asking again.");
      }
    } catch (error) {
      add("notice", error instanceof ModelError ? error.message : `Something went wrong: ${messageOf(error)}`);
      // A rejected key can't be fixed by asking again: ask for another one.
      if (error instanceof ModelError && error.kind === "auth") setKey({ status: "entering", saved: null });
    } finally {
      // A message sent since has the panel now: it is still waiting on Claude.
      if (latest()) {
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

  const settingsCard = (change: SettingsChange) => (
    <SettingsCard
      key={change.step}
      change={change}
      standing={
        doneSteps.at(-1) === change.step
          ? "latest"
          : doneSteps.includes(change.step)
            ? "buried"
            : redoStep === change.step
              ? "undone"
              : "gone"
      }
      onUndo={() => onUndoStep(change.step)}
    />
  );

  return (
    <aside className="chat" aria-label="Chat">
      <header className="chat-header">
        <strong>Claude</strong>
        <button
          type="button"
          className="quiet"
          title="Remove the whole conversation. The music is not touched."
          disabled={pending !== null || confirmingClear || conversation.length === 0}
          onClick={() => setConfirmingClear(true)}
        >
          Clear chat
        </button>
        {key.status === "ready" && (
          <button
            type="button"
            className="quiet"
            disabled={pending !== null}
            onClick={() => setKey({ status: "entering", saved: key.value })}
          >
            Change key
          </button>
        )}
      </header>

      {confirmingClear && (
        <div role="alertdialog" aria-label="Clear chat" className="chat-confirm">
          <p>
            Clear the whole conversation? It is removed from the saved project too and cannot be brought back. The
            music and the undo history are not touched.
          </p>
          <div className="proposal-actions">
            <button type="button" className="primary" autoFocus disabled={pending !== null} onClick={clear}>
              Clear
            </button>
            <button type="button" onClick={() => setConfirmingClear(false)}>
              Cancel
            </button>
          </div>
        </div>
      )}

      <div className="chat-messages" ref={listRef}>
        {storageError && (
          <p role="alert" className="chat-entry from-notice">
            {storageError}
          </p>
        )}
        <EarlierConversation earlier={earlier} />
        {earlier !== null && earlier.length > 0 && (
          <div role="separator" aria-label="Earlier session" className="chat-divider">
            Earlier session · Claude starts fresh from here
          </div>
        )}
        {conversation.length === 0 && !pending && key.status === "ready" && (
          <p className="muted">
            Select some notes and ask about them, or ask for a change. Claude's changes to the notes arrive as a
            proposal you accept or reject.
          </p>
        )}
        {entries.map((entry) => (
          <div key={entry.id} data-entry className={`chat-entry from-${entry.from}`}>
            {entry.text}
            {entry.proposal && (
              <ProposalCard
                open={proposal?.id === entry.proposal.id ? proposal : null}
                accepted={accepted.find((a) => a.id === entry.proposal?.id)}
                onAccept={onAccept}
                onReject={onReject}
                onHear={onHear}
                onSelect={onSelectVariation}
              />
            )}
            {entry.settings?.map(settingsCard)}
          </div>
        ))}
        {/* An open proposal whose card went with a cleared conversation still needs somewhere to be answered. */}
        {proposal && !pending && !entries.some((entry) => entry.proposal?.id === proposal.id) && (
          <div data-entry className="chat-entry from-notice">
            This proposal is still open.
            <ProposalCard
              open={proposal}
              accepted={undefined}
              onAccept={onAccept}
              onReject={onReject}
              onHear={onHear}
              onSelect={onSelectVariation}
            />
          </div>
        )}
        {pending && (
          <div data-entry className="chat-entry from-claude" aria-live="polite">
            {pending.text || <span className="muted">{pending.activity ?? "Thinking…"}</span>}
            {/* Claude has written notes but not finished talking: the proposal can be acted on already. */}
            {proposal && written.current?.id === proposal.id && !carded.current.has(proposal.id) && (
              <ProposalCard
                open={proposal}
                accepted={undefined}
                onAccept={onAccept}
                onReject={onReject}
                onHear={onHear}
                onSelect={onSelectVariation}
              />
            )}
            {/* Settings Claude has already changed, before it has finished talking. */}
            {applied.current.map(settingsCard)}
          </div>
        )}
      </div>

      {key.status === "entering" && (
        <form
          className="chat-form"
          onSubmit={(event) => {
            event.preventDefault();
            saveKey();
          }}
        >
          <label htmlFor="api-key">Anthropic API key</label>
          <input
            id="api-key"
            ref={inputRef as RefObject<HTMLInputElement | null>}
            type="password"
            autoComplete="off"
            value={keyDraft}
            onChange={(event) => setKeyDraft(event.target.value)}
          />
          <p className="muted small">Kept in your macOS Keychain and sent only to Anthropic.</p>
          {keyError && <p className="chat-entry from-notice">{keyError}</p>}
          <button type="submit" className="primary" disabled={!keyDraft.trim()}>
            Save key
          </button>
          {key.saved !== null && (
            <button
              type="button"
              onClick={() => {
                setKeyDraft("");
                setKeyError(null);
                setKey({ status: "ready", value: key.saved as string });
              }}
            >
              Keep the current key
            </button>
          )}
        </form>
      )}

      {key.status === "ready" && (
        <div className="chat-form">
          <textarea
            ref={inputRef as RefObject<HTMLTextAreaElement | null>}
            aria-label="Ask Claude"
            rows={3}
            placeholder={
              selection.length > 0
                ? `Ask about the ${selection.length === 1 ? "selected note" : `${selection.length} selected notes`}`
                : "Ask about the clip, or ask for a change"
            }
            value={draft}
            onChange={(event) => setDraft(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
                event.preventDefault();
                // With nothing typed, Enter answers the open proposal instead. Not on
                // a held key, and not mid-reply: the card is not on screen yet.
                if (draft.trim()) send();
                else if (proposal && !pending && !event.repeat) onAccept();
              } else if (event.key === "Escape" && !event.nativeEvent.isComposing && pending) {
                // While Claude is answering, Escape stops it (and leaves any draft).
                stop();
              } else if (event.key === "Escape" && !event.nativeEvent.isComposing) {
                // Rejects the open proposal only from an empty box; with a draft
                // typed, Escape just leaves the box, as it does without a proposal.
                if (proposal && !draft.trim()) onReject();
                else event.currentTarget.blur();
              }
            }}
          />
          {pending ? (
            <div className="chat-answering">
              <button
                type="button"
                onClick={() => {
                  stop();
                  // The button is about to go: the keyboard returns to the box.
                  inputRef.current?.focus();
                }}
              >
                Stop
              </button>
              <p className="muted small">Esc here or ⌘. anywhere stops Claude · Enter stops it and sends this instead</p>
            </div>
          ) : (
            <p className="muted small">Enter to send · Shift+Enter for a new line · ⌘K or / to come here</p>
          )}
        </div>
      )}
    </aside>
  );
}
