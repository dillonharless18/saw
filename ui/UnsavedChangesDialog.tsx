// Asked before the open project is left (New, Open, closing the window,
// Quit) while it has unsaved changes: save them, drop them, or stay.

import { AskedOnTop } from "./AskedOnTop";

export interface UnsavedChangesDialogProps {
  /** The project's name, as the window's title shows it. */
  name: string;
  /** Why saving from here failed, if it did. The dialog stays up. */
  error: string | null;
  /** Whether the save is under way: no answer can be given until it is done. */
  saving: boolean;
  /** Save, then go ahead with whatever was asked for. */
  onSave(): void;
  /** Go ahead without saving. */
  onDiscard(): void;
  /** Stay: nothing changes. */
  onCancel(): void;
}

export function UnsavedChangesDialog({ name, error, saving, onSave, onDiscard, onCancel }: UnsavedChangesDialogProps) {
  return (
    <AskedOnTop>
      <form
        role="alertdialog"
        aria-modal="true"
        aria-label="Unsaved changes"
        className="dialog"
        onSubmit={(event) => {
          event.preventDefault();
          if (!saving) onSave();
        }}
      >
        <strong>Save changes to “{name}”?</strong>
        <p className="muted small">Your changes will be lost if you don't save them.</p>
        {error && (
          <p role="alert" className="chat-entry from-notice">
            {error}
          </p>
        )}
        <div className="dialog-actions">
          <button type="submit" className="primary" autoFocus disabled={saving}>
            {saving ? "Saving…" : "Save"}
          </button>
          <button type="button" disabled={saving} onClick={onDiscard}>
            Don't Save
          </button>
          <button type="button" className="quiet" disabled={saving} onClick={onCancel}>
            Cancel
          </button>
        </div>
      </form>
    </AskedOnTop>
  );
}
