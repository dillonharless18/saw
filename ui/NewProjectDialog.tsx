import { useState } from "react";

import type { TimeSignature } from "./bridge";
import { OFFERED_TIME_SIGNATURES, timeSignatureOf } from "./model/timeSignatures";

const DEFAULT_METER = "4/4";

export interface NewProjectDialogProps {
  error: string | null;
  blocked: string | null;
  onCreate(meter: TimeSignature): void;
  onDemo(): void;
  onCancel(): void;
}

export function NewProjectDialog({ error, blocked, onCreate, onDemo, onCancel }: NewProjectDialogProps) {
  const [meter, setMeter] = useState<string>(DEFAULT_METER);
  return (
    <div className="dialog-backdrop" onMouseDown={(event) => event.target === event.currentTarget && onCancel()}>
      <form
        role="dialog"
        aria-modal="true"
        aria-label="New project"
        className="dialog"
        onSubmit={(event) => {
          event.preventDefault();
          if (!blocked) onCreate(timeSignatureOf(meter));
        }}
      >
        <strong>New project</strong>
        <p className="muted small">
          This replaces the open project. The chat and the undo history start afresh.
        </p>
        <label>
          Meter{" "}
          <select aria-label="Meter" autoFocus value={meter} onChange={(event) => setMeter(event.target.value)}>
            {OFFERED_TIME_SIGNATURES.map((m) => (
              <option key={m} value={m}>
                {m}
              </option>
            ))}
          </select>
        </label>
        <p className="muted small">
          Create starts empty in that meter: 4 bars at 120 bpm with one synth track. The meter can be changed later
          in the toolbar. New from demo opens the demo loop instead (4/4).
        </p>
        {blocked && <p className="muted small">{blocked}</p>}
        {error && (
          <p role="alert" className="chat-entry from-notice">
            {error}
          </p>
        )}
        <div className="dialog-actions">
          <button type="submit" className="primary" disabled={blocked !== null}>
            Create
          </button>
          <button type="button" disabled={blocked !== null} onClick={onDemo}>
            New from demo
          </button>
          <button type="button" className="quiet" onClick={onCancel}>
            Cancel
          </button>
        </div>
      </form>
    </div>
  );
}
