// The chat panel beside the piano roll: ask Claude about the music.
// Read-only for now; Claude sees notes through the selection context and the
// read_region tool, and changes nothing.

import { useEffect, useMemo, useRef, useState, type RefObject } from "react";

import type { Bridge, NoteRef } from "../bridge";
import { messageOf } from "../errors";
import { ask, type ChatEvent } from "../model/chat";
import { ModelError, type ModelMessage, type ModelProvider, type ToolCall } from "../model/provider";
import { readRegionTool } from "../model/tools";
import { SYSTEM_PROMPT, withContext } from "./systemPrompt";

interface Entry {
  id: number;
  /** A notice is the app speaking: an error, a refusal, a cut-off reply. */
  from: "user" | "claude" | "notice";
  text: string;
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
}

function describeToolCall(call: ToolCall): string {
  const input = (call.input ?? {}) as Record<string, unknown>;
  if (call.name === "read_region") return `Reading bars ${input.start_bar} to ${input.end_bar}…`;
  return `Using ${call.name}…`;
}

export function ChatPanel({ bridge, selection, createProvider, inputRef }: ChatPanelProps) {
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
  const tools = useMemo(() => [readRegionTool(bridge)], [bridge]);

  // Keep the newest message in view.
  useEffect(() => {
    const list = listRef.current;
    if (list) list.scrollTop = list.scrollHeight;
  }, [entries, pending]);

  function add(from: Entry["from"], text: string) {
    const id = nextId.current++;
    setEntries((all) => [...all, { id, from, text }]);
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
            Select some notes and ask about them, or ask about the whole clip. Claude can read the music but not change
            it yet.
          </p>
        )}
        {entries.map((entry) => (
          <p key={entry.id} className={`chat-entry from-${entry.from}`}>
            {entry.text}
          </p>
        ))}
        {pending && (
          <p className="chat-entry from-claude" aria-live="polite">
            {pending.text || <span className="muted">{pending.activity ?? "Thinking…"}</span>}
          </p>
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
                : "Ask about the clip"
            }
            value={draft}
            onChange={(event) => setDraft(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
                event.preventDefault();
                send();
              } else if (event.key === "Escape") {
                event.currentTarget.blur();
              }
            }}
          />
          <p className="muted small">Enter to send · Shift+Enter for a new line · ⌘K or / to come here</p>
        </div>
      )}
    </aside>
  );
}
