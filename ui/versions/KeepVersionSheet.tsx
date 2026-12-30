import { useId, useState } from "react";

import { useDrawnOverTheWindow } from "../drawnOverTheWindow";
import { messageOf } from "../errors";
import { closingOnEscape } from "../keyPress";

export const KEEP_THIS_VERSION = "Keep This Version";

export interface KeepVersionSheetProps {
  onKeep(name: string): Promise<unknown>;
  onClose(): void;
}

export function KeepVersionSheet({ onKeep, onClose }: KeepVersionSheetProps) {
  const { close, drawOverTheWindow } = useDrawnOverTheWindow(onClose);
  const titleId = useId();
  const [name, setName] = useState("");
  const [refused, setRefused] = useState<string | null>(null);
  const [keeping, setKeeping] = useState(false);

  const keep = async () => {
    setKeeping(true);
    try {
      await onKeep(name);
      close();
    } catch (why: unknown) {
      setRefused(messageOf(why));
      setKeeping(false);
    }
  };

  return drawOverTheWindow(
    <div className="dialog-backdrop">
      <form
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        className="dialog"
        onKeyDown={closingOnEscape(close)}
        onSubmit={(event) => {
          event.preventDefault();
          void keep();
        }}
      >
        <h2 id={titleId}>{KEEP_THIS_VERSION}</h2>
        <p className="muted small">Keeps the song and its conversation as they are now, unsaved changes included, under a name. File ▸ Kept Versions… opens it again.</p>
        <label>
          Name{" "}
          <input
            autoFocus
            value={name}
            placeholder="before the new chorus"
            onChange={(event) => {
              setName(event.target.value);
              setRefused(null);
            }}
          />
        </label>
        {refused !== null && (
          <p role="alert" className="chat-entry from-notice">
            {refused}
          </p>
        )}
        <div className="dialog-actions">
          <button type="submit" className="primary" disabled={keeping || name.trim() === ""}>
            Keep
          </button>
          <button type="button" className="quiet" onClick={() => close()}>
            Cancel
          </button>
        </div>
      </form>
    </div>,
  );
}
