import { useId } from "react";

export interface ChoiceWords {
  label: string;
  line: string;
}

interface ChoiceGroupProps<T extends string> {
  legend: string;
  choices: readonly T[];
  words: Record<T, ChoiceWords>;
  picked: T;
  hintId: string;
  onPick(choice: T): void;
}

export function ChoiceGroup<T extends string>({ legend, choices, words, picked, hintId, onPick }: ChoiceGroupProps<T>) {
  const ids = useId();
  return (
    <fieldset className="settings-choice" aria-describedby={hintId}>
      <legend>{legend}</legend>
      {choices.map((each) => (
        <div key={each} className="settings-option">
          <label className="dialog-check">
            <input type="radio" name={ids} value={each} checked={each === picked} aria-describedby={`${ids}-${each}`} onChange={() => onPick(each)} />
            {words[each].label}
          </label>
          <p id={`${ids}-${each}`} className="settings-hint">
            {words[each].line}
          </p>
        </div>
      ))}
    </fieldset>
  );
}
