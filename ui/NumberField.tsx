import { useEffect, useRef, useState } from "react";

type NoOneValue = null;
type ShownInAnEmptyBoxForNoOneValue = string;
type ChangesWheneverTheCoreHasAnswered = unknown;
type WidthInCharacters = number;

export interface NumberFieldProps {
  label: string;
  caption?: string;
  value: number | NoOneValue;
  placeholder?: ShownInAnEmptyBoxForNoOneValue;
  revision: ChangesWheneverTheCoreHasAnswered;
  min: number;
  max: number;
  pattern: RegExp;
  range: string;
  size: WidthInCharacters;
  unit?: string;
  step?: number;
  onChange(value: number): void;
}

const shown = (value: number | NoOneValue) => (value === null ? "" : String(value));

const isEmptyBoxLeftEmpty = (value: number | NoOneValue, draft: string) => value === null && draft.trim() === "";

const numberTyped = (draft: string, pattern: RegExp) => (pattern.test(draft.trim()) ? Number(draft) : NaN);

const leaveGivingKeysBack = (input: HTMLInputElement) => input.blur();

const STEP_KEYS: Readonly<Record<string, number>> = { ArrowUp: 1, ArrowDown: -1 };

const stepped = (value: number | NoOneValue, by: number, min: number, max: number) =>
  value === null ? null : Math.min(max, Math.max(min, value + by));

function useDraftFollowingTheCore(value: number | NoOneValue, revision: ChangesWheneverTheCoreHasAnswered) {
  const [draft, setDraft] = useState(shown(value));
  const [refused, setRefused] = useState(false);
  const backToTheCoresValue = () => {
    setDraft(shown(value));
    setRefused(false);
  };
  useEffect(backToTheCoresValue, [value, revision]);
  return { draft, setDraft, refused, setRefused, backToTheCoresValue };
}

export function NumberField({
  label,
  caption = label,
  value,
  placeholder,
  revision,
  min,
  max,
  pattern,
  range,
  size,
  unit,
  step,
  onChange,
}: NumberFieldProps) {
  const { draft, setDraft, refused, setRefused, backToTheCoresValue } = useDraftFollowingTheCore(value, revision);
  const leavingByEscape = useRef(false);

  function send(next: number) {
    onChange(next);
  }

  function proposeWhatWasTyped() {
    if (isEmptyBoxLeftEmpty(value, draft)) {
      setRefused(false);
      return;
    }
    const wanted = numberTyped(draft, pattern);
    const allowed = wanted >= min && wanted <= max;
    setRefused(!allowed);
    if (allowed && wanted !== value) send(wanted);
    else setDraft(shown(value));
  }

  function stepBy(by: number) {
    const next = stepped(value, by, min, max);
    if (next !== null && next !== value) send(next);
  }

  function leaveByEscape(input: HTMLInputElement) {
    leavingByEscape.current = true;
    backToTheCoresValue();
    leaveGivingKeysBack(input);
  }

  return (
    <label className="muted" title={range}>
      {caption}{" "}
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
          if (leavingByEscape.current) leavingByEscape.current = false;
          else proposeWhatWasTyped();
        }}
        onKeyDown={(event) => {
          const direction = STEP_KEYS[event.key];
          if (step !== undefined && direction !== undefined) {
            event.preventDefault();
            stepBy(direction * step);
          } else if (event.key === "Enter") leaveGivingKeysBack(event.currentTarget);
          else if (event.key === "Escape") leaveByEscape(event.currentTarget);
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
