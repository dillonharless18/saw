import { useId, useRef, useState, type KeyboardEvent, type ReactNode, type RefObject } from "react";

import { DICTATION_KEY_NAME } from "../appKeys";
import { dismissingOnClick, dismissingOnEscape, type Dismiss } from "../givingKeysBack";
import { MenuPanel } from "../MenuPanel";
import type { MenuAt } from "../useKeptOnScreen";
import { FormattedReply } from "./FormattedReply";
import { stepsSummary } from "./stepList";
import type { WhatClaudeHas } from "./restoredHistory";
import { carriesFiles, carriesText } from "./fileDrops";

interface ChatHeaderProps {
  canClear: boolean;
  keyReady: boolean;
  answering: boolean;
  moreButton: RefObject<HTMLButtonElement | null>;
  onClear(): void;
  onChangeKey(): void;
}

const MORE_WORDS = "Clear chat, API key…";

export function ChatHeader({ canClear, keyReady, answering, moreButton, onClear, onChangeKey }: ChatHeaderProps) {
  const [at, setAt] = useState<MenuAt | null>(null);
  const closedByThisPress = useRef(false);
  const close = () => {
    setAt(null);
    moreButton.current?.focus();
  };
  const chosen = (action: () => void) => () => {
    setAt(null);
    action();
  };
  return (
    <header className="chat-header">
      <strong>Claude</strong>
      <button
        ref={moreButton}
        type="button"
        className="quiet chat-more"
        aria-label="More"
        aria-haspopup="menu"
        aria-expanded={at !== null}
        title={MORE_WORDS}
        onMouseDown={() => {
          closedByThisPress.current = at !== null;
        }}
        onClick={(event) => {
          if (closedByThisPress.current) {
            closedByThisPress.current = false;
            return;
          }
          const edge = event.currentTarget.getBoundingClientRect();
          setAt({ x: edge.left, y: edge.bottom });
        }}
      >
        •••
      </button>
      {at && (
        <MenuPanel label="Claude" at={at} className="clip-menu track-menu" onClose={close}>
          <button type="button" role="menuitem" title="Remove the whole conversation. The music is not touched." disabled={!canClear} onClick={chosen(onClear)}>
            Clear chat
          </button>
          {keyReady && (
            <button type="button" role="menuitem" title="Change the Anthropic API key Claude uses" disabled={answering} onClick={chosen(onChangeKey)}>
              API key…
            </button>
          )}
        </MenuPanel>
      )}
    </header>
  );
}

export function ClearConfirm({ answering, onClear, onCancel }: { answering: boolean; onClear(): void; onCancel: Dismiss }) {
  const warning = useId();
  return (
    <div role="alertdialog" aria-label="Clear chat" aria-describedby={warning} className="chat-confirm" onKeyDown={dismissingOnEscape(onCancel)}>
      <p id={warning}>
        Clear the whole conversation? It is removed from the saved project too and cannot be brought back. The music, the
        undo history and the Lyrics list are not touched.
      </p>
      <div className="proposal-actions">
        <button type="button" disabled={answering} onClick={onClear}>
          Clear
        </button>
        <button type="button" autoFocus onClick={dismissingOnClick(onCancel)}>
          Cancel
        </button>
      </div>
    </div>
  );
}

interface KeyFormProps {
  inputRef: RefObject<HTMLInputElement | null>;
  keyDraft: string;
  keyError: string | null;
  current: string | null;
  onDraft(value: string): void;
  onSave(): void;
  onKeep(current: string): void;
}

export function KeyForm({ inputRef, keyDraft, keyError, current, onDraft, onSave, onKeep }: KeyFormProps) {
  return (
    <form
      className="chat-form"
      onSubmit={(event) => {
        event.preventDefault();
        onSave();
      }}
    >
      <label htmlFor="api-key">Anthropic API key</label>
      <input
        id="api-key"
        ref={inputRef}
        type="password"
        autoComplete="off"
        value={keyDraft}
        onChange={(event) => onDraft(event.target.value)}
      />
      <p className="muted small">Kept in your macOS Keychain and sent only to Anthropic.</p>
      {keyError && <p className="chat-entry from-notice">{keyError}</p>}
      <button type="submit" className="primary" disabled={!keyDraft.trim()}>
        Save key
      </button>
      {current !== null && (
        <button type="button" onClick={() => onKeep(current)}>
          Keep the current API key
        </button>
      )}
    </form>
  );
}

interface DraftBoxProps {
  inputRef: RefObject<HTMLTextAreaElement | null>;
  placeholder: string;
  draft: string;
  answering: boolean;
  answersAQuestion: boolean;
  quoted: ReactNode;
  pictures: ReactNode;
  pictureNotice: string | null;
  onFiles(files: readonly File[]): void;
  onDraft(value: string): void;
  onKeyDown(event: KeyboardEvent<HTMLTextAreaElement>): void;
  onStop(): void;
  dictation: DraftDictation;
}

interface DictateButtonProps {
  listening: boolean;
  recording: boolean;
  onDictate(): void;
}

type DraftDictation = DictateButtonProps & { notice: string | null };

function DictateButton({ listening, recording, onDictate }: DictateButtonProps) {
  return (
    <button
      type="button"
      aria-label="Dictate"
      aria-pressed={listening}
      className={listening ? "dictate listening" : "dictate"}
      title={listening ? `Listening: press again, ${DICTATION_KEY_NAME} or Esc to stop` : `Talk into the box (${DICTATION_KEY_NAME})`}
      disabled={recording && !listening}
      onMouseDown={(event) => event.preventDefault()}
      onClick={onDictate}
    >
      {listening ? "● Listening" : "🎙 Talk"}
    </button>
  );
}

export function DraftBox({ inputRef, placeholder, draft, answering, answersAQuestion, quoted, pictures, pictureNotice, onFiles, onDraft, onKeyDown, onStop, dictation }: DraftBoxProps) {
  return (
    <div
      className="chat-form"
      onDragOver={(event) => {
        if (carriesFiles(event.dataTransfer)) event.preventDefault();
      }}
      onDrop={(event) => {
        if (!carriesFiles(event.dataTransfer)) return;
        event.preventDefault();
        onFiles([...event.dataTransfer.files]);
      }}
    >
      {quoted}
      {pictures}
      <textarea
        ref={inputRef}
        aria-label="Ask Claude"
        rows={3}
        placeholder={placeholder}
        value={draft}
        onChange={(event) => onDraft(event.target.value)}
        onKeyDown={onKeyDown}
        onPaste={(event) => {
          const files = [...event.clipboardData.files];
          if (files.length === 0) return;
          if (!carriesText(event.clipboardData)) event.preventDefault();
          onFiles(files);
        }}
      />
      {pictureNotice && (
        <p role="alert" className="small">
          {pictureNotice}
        </p>
      )}
      {dictation.notice && (
        <p role="alert" className="small">
          {dictation.notice}
        </p>
      )}
      <div className="chat-draft-tools">
        <DictateButton {...dictation} />
        <DraftHint answering={answering} answersAQuestion={answersAQuestion} listening={dictation.listening} onStop={onStop} />
      </div>
    </div>
  );
}

const ENTER_WHILE_ANSWERING = {
  question: "Enter answers Claude's question with this",
  reply: "Enter sends this to Claude as it works",
};

function DraftHint({ answering, answersAQuestion, listening, onStop }: { answering: boolean; answersAQuestion: boolean; listening: boolean; onStop(): void }) {
  if (answering)
    return (
      <div className="chat-answering">
        <button type="button" onClick={onStop}>
          Stop
        </button>
        <p className="muted small">Esc here or ⌘. anywhere stops Claude · {ENTER_WHILE_ANSWERING[answersAQuestion ? "question" : "reply"]}</p>
      </div>
    );
  if (listening) return <p className="muted small">Listening: your words go in the box · press Listening, {DICTATION_KEY_NAME} or Esc to stop · Enter sends</p>;
  return <p className="muted small">Enter to send · Shift+Enter for a new line · ⌘K or / to come here · {DICTATION_KEY_NAME} to talk</p>;
}

export function LiveReply({ text, children }: { text: string; children: ReactNode }) {
  return (
    <div data-entry className="chat-entry from-claude live-reply" aria-live="polite">
      <FormattedReply text={text} arriving />
      {children}
    </div>
  );
}

export function StepList({ steps }: { steps: readonly string[] | undefined }) {
  if (!steps || steps.length === 0) return null;
  return (
    <details className="chat-steps" aria-label="Steps Claude took">
      <summary>{stepsSummary(steps)}</summary>
      <ol>
        {steps.map((step, place) => (
          <li key={place}>{step}</li>
        ))}
      </ol>
    </details>
  );
}

export function StatusLine({ status }: { status: string }) {
  return (
    <p role="status" aria-label="Claude is working" className="chat-status muted">
      <span className="chat-status-dot" aria-hidden="true" />
      {status}
    </p>
  );
}

export function NewMessageButton({ onClick }: { onClick(): void }) {
  return (
    <button type="button" className="chat-new-below" onClick={onClick}>
      New message ↓
    </button>
  );
}

export function EmptyHint() {
  return (
    <p className="muted">
      Select some notes and ask about them, or ask for a change. Claude's changes to the notes arrive as a proposal you
      accept or reject.
    </p>
  );
}

const WHAT_CLAUDE_HAS_WORDS: Record<WhatClaudeHas, string> = {
  all: "Earlier session · Claude has this conversation",
  recentAndSummary: "Earlier session · Claude has the recent part and a summary of the rest",
  none: "Earlier session · Claude starts fresh from here",
};

export function EarlierDivider({ claudeHas }: { claudeHas: WhatClaudeHas }) {
  return (
    <div role="separator" aria-label="Earlier session" className="chat-divider">
      {WHAT_CLAUDE_HAS_WORDS[claudeHas]}
    </div>
  );
}
