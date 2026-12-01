export interface DiscardProposalDialogProps {
  onDiscard(): void;
  onCancel(): void;
}

export function DiscardProposalDialog({ onDiscard, onCancel }: DiscardProposalDialogProps) {
  return (
    <div className="dialog-backdrop">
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
        <div className="dialog-actions">
          <button type="button" onClick={onDiscard}>
            Discard proposal
          </button>
          <button type="submit" className="primary" autoFocus>
            Cancel
          </button>
        </div>
      </form>
    </div>
  );
}
