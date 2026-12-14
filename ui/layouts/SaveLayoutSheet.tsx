import { useId, useState } from "react";

import { messageOf } from "../errors";

export const SAVE_LAYOUT_TITLE = "Save Layout";

export interface SaveLayoutSheetProps {
  onSave(name: string): Promise<void>;
  onClose(): void;
}

export function SaveLayoutSheet({ onSave, onClose }: SaveLayoutSheetProps) {
  const titleId = useId();
  const [name, setName] = useState("");
  const [refused, setRefused] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const save = async () => {
    setSaving(true);
    try {
      await onSave(name);
      onClose();
    } catch (why: unknown) {
      setRefused(messageOf(why));
      setSaving(false);
    }
  };

  return (
    <div className="dialog-backdrop">
      <form
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        className="dialog"
        onSubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        <h2 id={titleId}>{SAVE_LAYOUT_TITLE}</h2>
        <p className="muted small">
          A layout keeps which toolbar controls and track-head parts show, the song map, the sound menus and whether other tracks’ notes show behind. View ▸ Layouts applies it to any project.
        </p>
        <label>
          Name{" "}
          <input autoFocus value={name} onChange={(event) => {
              setName(event.target.value);
              setRefused(null);
            }} />
        </label>
        {refused !== null && (
          <p role="alert" className="chat-entry from-notice">
            {refused}
          </p>
        )}
        <div className="dialog-actions">
          <button type="submit" className="primary" disabled={saving || name.trim() === ""}>
            Save
          </button>
          <button type="button" className="quiet" onClick={onClose}>
            Cancel
          </button>
        </div>
      </form>
    </div>
  );
}
