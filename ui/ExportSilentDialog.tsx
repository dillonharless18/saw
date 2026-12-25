import { AskedOnTop } from "./AskedOnTop";
import { silentTracksQuestion } from "./silentTracks";

export interface ExportSilentDialogProps {
  count: number;
  onLeaveOut(): void;
  onInclude(): void;
}

export function ExportSilentDialog({ count, onLeaveOut, onInclude }: ExportSilentDialogProps) {
  const question = silentTracksQuestion(count);
  return (
    <AskedOnTop>
      <form
        role="alertdialog"
        aria-modal="true"
        aria-label={question}
        className="dialog"
        onSubmit={(event) => {
          event.preventDefault();
          onLeaveOut();
        }}
      >
        <strong>{question}</strong>
        <div className="dialog-actions">
          <button type="submit" className="primary" autoFocus>
            Leave Out
          </button>
          <button type="button" className="quiet" onClick={onInclude}>
            Include
          </button>
        </div>
      </form>
    </AskedOnTop>
  );
}
