import { AskedOnTop } from "./AskedOnTop";

export type SaveFirstWhy = "audio" | "versions";

const SAVE_FIRST_BECAUSE: Record<SaveFirstWhy, string> = {
  audio: "Imported and bounced audio is kept in the project's folder, so the project needs one first.",
  versions: "Named versions are kept in the project's folder, so the project needs one first.",
};

export interface SaveFirstDialogProps {
  why?: SaveFirstWhy;
  onSave(): void;
  onCancel(): void;
}

export function SaveFirstDialog({ why = "audio", onSave, onCancel }: SaveFirstDialogProps) {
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
        <p className="muted small">{SAVE_FIRST_BECAUSE[why]}</p>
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
