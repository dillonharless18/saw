import { useEffect, useId, useState, type FormEvent } from "react";

import type { Bridge, Preference, PreferenceChange } from "../bridge";
import { messageOf } from "../errors";
import { dismissingOnClick, useKeysBackToOpener, type Dismiss } from "../givingKeysBack";
import { preferencesSent, MOST_PREFERENCE_CHARACTERS } from "../model/preferences";

export type PreferencesBridge = Pick<Bridge, "preferences" | "changePreferences">;

interface Editing {
  at: number;
  draft: string;
}

const counted = (count: number, one: string, many: string) => `${count} ${count === 1 ? one : many}`;

export function preferencesHint(kept: readonly Preference[], remembering: boolean): string | null {
  if (kept.length === 0) return "Nothing yet.";
  if (!remembering) return "Remembering is off: Claude is sent none of these. They are kept until you delete them.";
  const { leftOut } = preferencesSent(kept);
  return leftOut > 0 ? `The ${counted(leftOut, "oldest is", "oldest are")} not sent: Claude is sent the newest that fit.` : null;
}

function PreferenceEdit({ draft, onDraft, onSave, onCancel }: { draft: string; onDraft: (draft: string) => void; onSave: (event: FormEvent) => void; onCancel: () => void }) {
  return (
    <form onSubmit={onSave} className="preferences-edit">
      <input aria-label="Preference" value={draft} maxLength={MOST_PREFERENCE_CHARACTERS} onChange={(event) => onDraft(event.target.value)} autoFocus />
      <button type="submit" className="primary" disabled={!draft.trim()}>
        Save
      </button>
      <button type="button" onClick={onCancel}>
        Cancel
      </button>
    </form>
  );
}

function PreferenceShown({ preference, onEdit, onDelete }: { preference: Preference; onEdit: () => void; onDelete: () => void }) {
  return (
    <>
      <span>{preference.text}</span>
      <span className="muted small"> Added {preference.added}</span>
      <button type="button" aria-label={`Edit ${preference.text}`} onClick={onEdit}>
        Edit
      </button>
      <button type="button" aria-label={`Delete ${preference.text}`} onClick={onDelete}>
        Delete
      </button>
    </>
  );
}

function AskingToDeleteAll({ count, onDeleteAll, onCancel }: { count: number; onDeleteAll: () => void; onCancel: Dismiss }) {
  const warning = useId();
  return (
    <div role="group" aria-label="Delete all preferences" aria-describedby={warning} className="settings-asking">
      <p id={warning}>Delete all {counted(count, "preference", "preferences")} Claude remembers? This cannot be undone.</p>
      <button type="button" onClick={onDeleteAll}>
        Delete All
      </button>
      <button type="button" autoFocus aria-describedby={warning} onClick={dismissingOnClick(onCancel)}>
        Cancel
      </button>
    </div>
  );
}

export function PreferencesList({ bridge, remembering }: { bridge: PreferencesBridge; remembering: boolean }) {
  const [kept, setKept] = useState<readonly Preference[] | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const [editing, setEditing] = useState<Editing | null>(null);
  const [deletingAll, setDeletingAll] = useState(false);
  const deleteAllQuestion = useKeysBackToOpener(() => setDeletingAll(false));

  useEffect(() => {
    bridge.preferences().then(setKept, (why: unknown) => setFailed(messageOf(why)));
  }, [bridge]);

  const change = (asked: PreferenceChange) =>
    bridge.changePreferences(asked).then(
      (now) => {
        setKept(now);
        setFailed(null);
        setEditing(null);
        setDeletingAll(false);
      },
      (why: unknown) => setFailed(messageOf(why)),
    );

  const save = (event: FormEvent) => {
    event.preventDefault();
    if (editing && editing.draft.trim()) void change({ action: "edit", at: editing.at, text: editing.draft });
  };

  const hint = kept && preferencesHint(kept, remembering);
  const someKept = kept !== null && kept.length > 0;

  return (
    <section aria-label="What Claude remembers" className="preferences settings-group settings-kept">
      <h3>What Claude Remembers</h3>
      {hint && <p className="settings-hint">{hint}</p>}
      {someKept && (
        <ul className="preferences-list">
          {kept.map((preference, at) => (
            <li key={`${at}-${preference.text}`}>
              {editing?.at === at ? (
                <PreferenceEdit draft={editing.draft} onDraft={(draft) => setEditing({ at, draft })} onSave={save} onCancel={() => setEditing(null)} />
              ) : (
                <PreferenceShown
                  preference={preference}
                  onEdit={() => setEditing({ at, draft: preference.text })}
                  onDelete={() => void change({ action: "delete", at })}
                />
              )}
            </li>
          ))}
        </ul>
      )}
      {someKept && !deletingAll && (
        <button ref={deleteAllQuestion.opener} type="button" onClick={() => setDeletingAll(true)}>
          Delete All
        </button>
      )}
      {deletingAll && kept !== null && (
        <AskingToDeleteAll count={kept.length} onDeleteAll={() => void change({ action: "deleteAll" })} onCancel={deleteAllQuestion.dismiss} />
      )}
      {failed !== null && <p role="alert">{failed}</p>}
    </section>
  );
}
