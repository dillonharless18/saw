import { AskedOnTop } from "../AskedOnTop";

export const APPLY_QUESTION = "Apply what you taught to the take you just made?";
export const APPLY_CHANGES = "SAW matches the take's hits again with what you taught, so some may move to another drum. Undo puts them back.";

export interface ApplyToTakeDialogProps {
  onApply(): void;
  onDontApply(): void;
}

export function ApplyToTakeDialog({ onApply, onDontApply }: ApplyToTakeDialogProps) {
  return (
    <AskedOnTop>
      <form
        role="alertdialog"
        aria-modal="true"
        aria-label={APPLY_QUESTION}
        className="dialog"
        onSubmit={(event) => {
          event.preventDefault();
          onApply();
        }}
      >
        <strong>{APPLY_QUESTION}</strong>
        <p className="muted small">{APPLY_CHANGES}</p>
        <div className="dialog-actions">
          <button type="submit" className="primary" autoFocus>
            Apply
          </button>
          <button type="button" className="quiet" onClick={onDontApply}>
            Don't Apply
          </button>
        </div>
      </form>
    </AskedOnTop>
  );
}
