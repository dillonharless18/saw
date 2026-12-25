import { useState } from "react";

import { AskedOnTop } from "./AskedOnTop";

export interface DiscardProposalDialogProps {
  onDiscard(dontAskAgain: boolean): void;
  onCancel(): void;
}

export function DiscardProposalDialog({ onDiscard, onCancel }: DiscardProposalDialogProps) {
  const [dontAskAgain, setDontAskAgain] = useState(false);
  return (
    <AskedOnTop>
      <form
        role="alertdialog"
        aria-modal="true"
        aria-label="Discard the proposal?"
        className="dialog"
        onSubmit={(event) => {
          event.preventDefault();
          onCancel();
        }}
      >
        <strong>Discard the proposal?</strong>
        <p className="muted small">You can bring it back from its card in the chat.</p>
        <label className="dialog-check small">
          <input type="checkbox" checked={dontAskAgain} onChange={(event) => setDontAskAgain(event.target.checked)} />
          Don't ask again
        </label>
        <div className="dialog-actions">
          <button type="button" onClick={() => onDiscard(dontAskAgain)}>
            Discard proposal
          </button>
          <button type="submit" className="primary" autoFocus>
            Cancel
          </button>
        </div>
      </form>
    </AskedOnTop>
  );
}
