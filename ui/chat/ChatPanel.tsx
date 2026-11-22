// The chat panel beside the piano roll: ask Claude about the music.
// Claude sees notes through the selection context and the read_region tool.
// Its edits (write_notes) arrive as a proposal: a card here and ghost notes
// on the roll, and nothing changes until the user accepts. Its changes to
// the project's settings (set_project) take effect at once: a card here says
// what changed and offers to undo it.

import { useEffect, useMemo, useRef, useState, type RefObject } from "react";

import type { Bridge, Hearing, NoteRef, ProjectView, ProposalView } from "../bridge";
import { messageOf } from "../errors";
import { ask, type ChatEvent } from "../model/chat";
import { ModelError, type ModelMessage, type ModelProvider, type ToolCall } from "../model/provider";
import { readRegionTool, setProjectTool, writeNotesTool } from "../model/tools";
import { SYSTEM_PROMPT, withContext } from "./systemPrompt";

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

/** The API key: not read yet, being entered (`saved` is the key to fall back to on cancel), or in use. */
type ApiKey = { status: "loading" } | { status: "entering"; saved: string | null } | { status: "ready"; value: string };

export interface ChatPanelProps {
  bridge: Bridge;
  selection: readonly NoteRef[];
  createProvider(apiKey: string): ModelProvider;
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
  if (call.name === "set_project") return "Changing the project…";
  return `Using ${call.name}…`;
}

const plural = (count: number) => `${count} ${count === 1 ? "note" : "notes"}`;

interface ProposalCardProps {
  /** The proposal itself while it is the open one; null once it is decided or overtaken. */
  open: ProposalView | null;
  /** How it was accepted, if it was. */
  accepted: AcceptedProposal | undefined;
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

function ProposalCard({ open, accepted, onAccept, onReject, onHear, onSelect }: ProposalCardProps) {
  const state = open ? "open" : accepted ? "accepted" : "discarded";
  return (
    <div role="group" aria-label="Proposed change" className={`proposal-card is-${state}`}>
      {open ? (
        <p>
          <strong>Proposed change:</strong> {plural(open.added.length)} in place of {open.removed.length}.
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
          written · ⌘Z undoes it
        </p>
      )}
      {state === "discarded" && <p className="muted small">Discarded</p>}
    </div>
  );
}

interface SettingsCardProps {
  change: SettingsChange;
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
        {change.changes.map((line) => (
          <li key={line}>{line}</li>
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

export function ChatPanel({
  bridge,
  selection,
  createProvider,
  inputRef,
  proposal,
  accepted,
  doneSteps,
  redoStep,
  onUndoStep,
  onBusy,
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

  const apiKey = key.status === "ready" ? key.value : null;
  const provider = useMemo(() => (apiKey ? createProvider(apiKey) : null), [apiKey, createProvider]);
  // The proposal Claude wrote while answering the current question, to hang on its reply.
  const written = useRef<ProposalLink | null>(null);
  const reportProject = useRef(onProject);
  reportProject.current = onProject;
  const openProposal = useRef(proposal);
  openProposal.current = proposal;
  // The settings changes Claude made while answering the current question, to hang on its reply.
  const applied = useRef<SettingsChange[]>([]);
  // Proposals that already have a card, so one that is added to later keeps its one card.
  const carded = useRef(new Set<number>());
  const tools = useMemo(
    () => [
      readRegionTool(bridge),
      writeNotesTool(bridge, (project) => {
        const opened = project.proposal;
        if (opened) written.current = { id: opened.id };
        reportProject.current(project);
      },
      { answering: () => written.current?.id ?? null, open: () => openProposal.current?.id ?? null }),
      setProjectTool(bridge, ({ step, changes, project }) => {
        applied.current = [...applied.current, { step, changes }];
        reportProject.current(project);
      }),
    ],
    [bridge],
  );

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
  }, [entries, pending]);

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
    setPending((now) => {
      if (!now) return now;
      if (event.type === "text") return { text: now.text + event.delta, activity: null };
      if (event.type === "restart") return { text: "", activity: null };
      return { ...now, activity: describeToolCall(event.call) };
    });
  }

  async function send() {
    const question = draft.trim();
    if (!question || pending || !provider) return;
    setDraft("");
    written.current = null;
    applied.current = [];
    add("user", question);
    setPending({ text: "", activity: null });
    try {
      const context = await bridge.chatContext([...selection]);
      const setup = { provider, tools, system: SYSTEM_PROMPT };
      const result = await ask(setup, history.current, withContext(context, question), onEvent);
      history.current = result.history;
      const { outcome } = result;
      if (outcome.status === "answered") {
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
      setPending(null);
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

      <div className="chat-messages" ref={listRef}>
        {entries.length === 0 && !pending && key.status === "ready" && (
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
              } else if (event.key === "Escape" && !event.nativeEvent.isComposing) {
                // Rejects the open proposal only from an empty box; with a draft
                // typed, Escape just leaves the box, as it does without a proposal.
                if (proposal && !draft.trim()) onReject();
                else event.currentTarget.blur();
              }
            }}
          />
          <p className="muted small">Enter to send · Shift+Enter for a new line · ⌘K or / to come here</p>
        </div>
      )}
    </aside>
  );
}
