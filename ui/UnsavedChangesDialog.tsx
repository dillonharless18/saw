import { AskedOnTop } from "./AskedOnTop";

export interface UnsavedChangesDialogProps {
  name: string;
  error: string | null;
  saving: boolean;
  onSave(): void;
  onDiscard(): void;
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
