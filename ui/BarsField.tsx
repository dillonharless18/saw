// The project's length in bars, edited in the header. The core owns the
// value: the field only proposes one, when you press Enter or leave it.

import { useEffect, useRef, useState } from "react";

/** The longest a project can be, as in the core. */
const MAX_BARS = 999;
const RANGE = `1 to ${MAX_BARS} bars`;

export interface BarsFieldProps {
  /** The project's current length. */
  bars: number;
  /** Changes whenever the core has answered, so the field shows the real length again even if it did not change. */
  revision: unknown;
  onChange(bars: number): void;
}

export function BarsField({ bars, revision, onChange }: BarsFieldProps) {
  const [draft, setDraft] = useState(String(bars));
  // Whether the last thing typed was refused, so the allowed range is shown.
  const [refused, setRefused] = useState(false);
  // Follow the project: an undo can change the length, and the core can refuse one.
  useEffect(() => setDraft(String(bars)), [bars, revision]);

  // Set while Escape is leaving the field, so that leaving does not apply what was typed.
  const abandoning = useRef(false);

  /** Apply what was typed if it is a whole number of bars in range; otherwise put the real length back. */
  function commit() {
    const wanted = /^\d+$/.test(draft.trim()) ? Number(draft) : NaN;
    const allowed = wanted >= 1 && wanted <= MAX_BARS;
    setRefused(!allowed);
    if (allowed && wanted !== bars) onChange(wanted);
    else setDraft(String(bars));
  }

  return (
    <label className="muted" title={RANGE}>
      Bars{" "}
      <input
        aria-label="Bars"
        className="number-field"
        type="text"
        inputMode="numeric"
        size={3}
        value={draft}
        onChange={(event) => {
          setDraft(event.target.value);
          setRefused(false);
        }}
        onBlur={() => {
          if (abandoning.current) abandoning.current = false;
          else commit();
        }}
        onKeyDown={(event) => {
          // Both leave the field, so the app's own keys (undo, play) work again straight away.
          if (event.key === "Enter") {
            event.currentTarget.blur();
          } else if (event.key === "Escape") {
            abandoning.current = true;
            setDraft(String(bars));
            setRefused(false);
            event.currentTarget.blur();
          }
        }}
      />
      {refused && (
        <span role="alert" className="small">
          {" "}
          {RANGE}
        </span>
      )}
    </label>
  );
}
