import { AskedOnTop } from "./AskedOnTop";

export interface SaveFirstDialogProps {
  onSave(): void;
  onCancel(): void;
}

export function SaveFirstDialog({ onSave, onCancel }: SaveFirstDialogProps) {
  return (
    <AskedOnTop>
      <form
        role="alertdialog"
        aria-modal="true"
        aria-label="Save the project first?"
        className="dialog"
        onSubmit={(event) => {
          event.preventDefault();
          onSave();
        }}
      >
        <strong>Save the project first?</strong>
        <p className="muted small">Imported audio is copied into the project's folder, so the project needs one before you import.</p>
        <div className="dialog-actions">
          <button type="submit" className="primary" autoFocus>
            Save…
          </button>
          <button type="button" className="quiet" onClick={onCancel}>
            Cancel
          </button>
        </div>
      </form>
    </AskedOnTop>
  );
}
