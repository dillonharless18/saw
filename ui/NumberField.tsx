// A number in the header that the core owns: the field only proposes a
// value, when you press Enter or leave it, and shows the real one again
// whenever the core has answered.

import { useEffect, useRef, useState } from "react";

export interface NumberFieldProps {
  /** Names the field, on screen and to assistive technology. */
  label: string;
  /** The real value, from the project. Null when there is no one value to show (notes that differ): the box is then empty. */
  value: number | null;
  /** What an empty box says, for a null value. */
  placeholder?: string;
  /** Changes whenever the core has answered, so the field shows the real value again even if it did not change. */
  revision: unknown;
  min: number;
  max: number;
  /** What a typed value must look like to be a number at all. */
  pattern: RegExp;
  /** The allowed range in words, shown as a hint and when a value is refused. */
  range: string;
  /** Width of the box, in characters. */
  size: number;
  /** The unit, shown after the box. */
  unit?: string;
  onChange(value: number): void;
}

const shown = (value: number | null) => (value === null ? "" : String(value));

export function NumberField({
  label,
  value,
  placeholder,
  revision,
  min,
  max,
  pattern,
  range,
  size,
  unit,
  onChange,
}: NumberFieldProps) {
  const [draft, setDraft] = useState(shown(value));
  // Whether the last thing typed was refused, so the allowed range is shown.
  const [refused, setRefused] = useState(false);
  // Follow the project: an undo can change the value, and the core can refuse one.
  useEffect(() => {
    setDraft(shown(value));
    // What was refused was about the value before.
    setRefused(false);
  }, [value, revision]);

  // Set while Escape is leaving the field, so that leaving does not apply what was typed.
  const abandoning = useRef(false);

  /** Apply what was typed if it is a number in range; otherwise put the real value back. */
  function commit() {
    // An empty box left empty asks for nothing.
    if (value === null && draft.trim() === "") {
      setRefused(false);
      return;
    }
    const wanted = pattern.test(draft.trim()) ? Number(draft) : NaN;
    const allowed = wanted >= min && wanted <= max;
    setRefused(!allowed);
    if (allowed && wanted !== value) onChange(wanted);
    else setDraft(shown(value));
  }

  return (
    <label className="muted" title={range}>
      {label}{" "}
      <input
        aria-label={label}
        className="number-field"
        type="text"
        inputMode="numeric"
        style={{ width: `${size}ch` }}
        value={draft}
        placeholder={placeholder}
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
            setDraft(shown(value));
            setRefused(false);
            event.currentTarget.blur();
          }
        }}
      />
      {unit && ` ${unit}`}
      {refused && (
        <span role="alert" className="small">
          {" "}
          {range}
        </span>
      )}
    </label>
  );
}
