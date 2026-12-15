import { useEffect, useState, type FormEvent } from "react";

import type { Bridge, Preference, PreferenceChange } from "../bridge";
import { messageOf } from "../errors";
import { preferencesSent, MOST_PREFERENCE_CHARACTERS } from "../model/preferences";

export type PreferencesBridge = Pick<Bridge, "preferences" | "changePreferences">;

interface Editing {
  at: number;
  draft: string;
}

const counted = (count: number, one: string, many: string) => `${count} ${count === 1 ? one : many}`;

export function PreferencesList({ bridge, remembering }: { bridge: PreferencesBridge; remembering: boolean }) {
  const [kept, setKept] = useState<readonly Preference[] | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const [editing, setEditing] = useState<Editing | null>(null);
  const [deletingAll, setDeletingAll] = useState(false);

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

  const leftOut = kept ? preferencesSent(kept).leftOut : 0;

  return (
    <section aria-label="What Claude remembers" className="preferences">
      <h3>What Claude Remembers</h3>
      {kept !== null && kept.length === 0 && <p className="settings-hint">Nothing yet.</p>}
      {kept !== null && kept.length > 0 && !remembering && (
        <p className="settings-hint">Remembering is off: Claude is sent none of these. They are kept until you delete them.</p>
      )}
      {remembering && leftOut > 0 && (
        <p className="settings-hint">The {counted(leftOut, "oldest is", "oldest are")} not sent: Claude is sent the newest that fit.</p>
      )}
      {kept !== null && kept.length > 0 && (
        <ul className="preferences-list">
          {kept.map((preference, at) => (
            <li key={`${at}-${preference.text}`}>
              {editing?.at === at ? (
                <form onSubmit={save} className="preferences-edit">
                  <input
                    aria-label="Preference"
                    value={editing.draft}
                    maxLength={MOST_PREFERENCE_CHARACTERS}
                    onChange={(event) => setEditing({ at, draft: event.target.value })}
                    autoFocus
                  />
                  <button type="submit" className="primary" disabled={!editing.draft.trim()}>
                    Save
                  </button>
                  <button type="button" onClick={() => setEditing(null)}>
                    Cancel
                  </button>
                </form>
              ) : (
                <>
                  <span>{preference.text}</span>
                  <span className="muted small"> Added {preference.added}</span>
                  <button type="button" aria-label={`Edit ${preference.text}`} onClick={() => setEditing({ at, draft: preference.text })}>
                    Edit
                  </button>
                  <button type="button" aria-label={`Delete ${preference.text}`} onClick={() => void change({ action: "delete", at })}>
                    Delete
                  </button>
                </>
              )}
            </li>
          ))}
        </ul>
      )}
      {kept !== null && kept.length > 0 && !deletingAll && (
        <button type="button" onClick={() => setDeletingAll(true)}>
          Delete All
        </button>
      )}
      {deletingAll && kept !== null && (
        <div role="group" aria-label="Delete all preferences">
          <p>Delete all {counted(kept.length, "preference", "preferences")} Claude remembers? This cannot be undone.</p>
          <button type="button" className="primary" onClick={() => void change({ action: "deleteAll" })}>
            Delete All
          </button>
          <button type="button" onClick={() => setDeletingAll(false)}>
            Cancel
          </button>
        </div>
      )}
      {failed !== null && <p role="alert">{failed}</p>}
    </section>
  );
}
