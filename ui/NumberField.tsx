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
  onStep?(value: number): void;
  onStepsEnd?(): void;
}

const shown = (value: number | NoOneValue) => (value === null ? "" : String(value));

const isEmptyBoxLeftEmpty = (value: number | NoOneValue, draft: string) => value === null && draft.trim() === "";

const numberTyped = (draft: string, pattern: RegExp) => (pattern.test(draft.trim()) ? Number(draft) : NaN);

const leaveGivingKeysBack = (input: HTMLInputElement) => input.blur();

const STEP_KEYS: Readonly<Record<string, number>> = { ArrowUp: 1, ArrowDown: -1 };

const toHundredths = (value: number) => Math.round(value * 100) / 100;

const stepped = (value: number | NoOneValue, by: number, min: number, max: number) =>
  value === null ? null : Math.min(max, Math.max(min, toHundredths(value + by)));

type SentButNotYetShown = readonly number[];

export const stepFrom = (value: number | NoOneValue, sentAhead: SentButNotYetShown) => sentAhead.at(-1) ?? value;

export const stillAhead = (sentAhead: SentButNotYetShown, shown: number | NoOneValue): SentButNotYetShown => {
  const answered = shown === null ? -1 : sentAhead.indexOf(shown);
  return answered < 0 ? [] : sentAhead.slice(answered + 1);
};

function useSentAheadOfTheCore(value: number | NoOneValue) {
  const sentAhead = useRef<SentButNotYetShown>([]);
  useEffect(() => {
    sentAhead.current = stillAhead(sentAhead.current, value);
  }, [value]);
  const forgetSentAhead = () => {
    sentAhead.current = [];
  };
  return { sentAhead, forgetSentAhead };
}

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
  onStep = onChange,
  onStepsEnd,
}: NumberFieldProps) {
  const { draft, setDraft, refused, setRefused, backToTheCoresValue } = useDraftFollowingTheCore(value, revision);
  const leavingByEscape = useRef(false);
  const { sentAhead, forgetSentAhead } = useSentAheadOfTheCore(value);
  const inARunOfSteps = useRef(false);

  function send(next: number, through = onChange) {
    sentAhead.current = [...sentAhead.current, next];
    through(next);
  }

  function endTheRunOfSteps() {
    if (!inARunOfSteps.current) return;
    inARunOfSteps.current = false;
    onStepsEnd?.();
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
    const from = stepFrom(value, sentAhead.current);
    const next = stepped(from, by, min, max);
    if (next === null || next === from) return;
    inARunOfSteps.current = true;
    send(next, onStep);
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
          endTheRunOfSteps();
          setDraft(event.target.value);
          setRefused(false);
        }}
        onBlur={() => {
          endTheRunOfSteps();
          forgetSentAhead();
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
