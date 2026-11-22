// The "New project" dialog: pick a meter and start empty, or start from the
// demo. The meter cannot be changed afterwards, which is why it is asked here.

import { useState } from "react";

import type { TimeSignature } from "./bridge";

/**
 * The meters on offer. Each bar is a whole number of quarter notes long, so
 * every grid step lines up with the bar lines.
 */
const METERS = ["4/4", "3/4", "2/4", "5/4", "6/8", "12/8"];
const DEFAULT_METER = "4/4";

function parseMeter(text: string): TimeSignature {
  const [numerator, denominator] = text.split("/").map(Number);
  return { numerator, denominator };
}

export interface NewProjectDialogProps {
  /** Why the last attempt failed, if it did. */
  error: string | null;
  /**
   * Why a project cannot be started right now, if it cannot (the core is
   * already opening one, or Claude is mid-answer). The dialog stays up.
   */
  blocked: string | null;
  onCreate(meter: TimeSignature): void;
  onDemo(): void;
  onCancel(): void;
}

export function NewProjectDialog({ error, blocked, onCreate, onDemo, onCancel }: NewProjectDialogProps) {
  const [meter, setMeter] = useState(DEFAULT_METER);
  return (
    <div className="dialog-backdrop" onMouseDown={(event) => event.target === event.currentTarget && onCancel()}>
      <form
        role="dialog"
        aria-modal="true"
        aria-label="New project"
        className="dialog"
        onSubmit={(event) => {
          event.preventDefault();
          if (!blocked) onCreate(parseMeter(meter));
        }}
      >
        <strong>New project</strong>
        <p className="muted small">
          This replaces the open project without saving it: save first (⌘S) to keep it. The chat and the undo history start afresh.
        </p>
        <label>
          Meter{" "}
          {/* The keyboard starts here, not on Create: ⌘N then Enter must not replace a project. */}
          <select aria-label="Meter" autoFocus value={meter} onChange={(event) => setMeter(event.target.value)}>
            {METERS.map((m) => (
              <option key={m} value={m}>
                {m}
              </option>
            ))}
          </select>
        </label>
        <p className="muted small">
          Create starts empty in that meter: 4 bars at 120 bpm with one synth track. The meter is fixed once the
          project is made. New from demo opens the demo loop instead (4/4).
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
