import { useEffect, useId, useState } from "react";

import type { Bridge } from "../bridge";
import { messageOf } from "../errors";
import { CLAUDE_MODELS, EFFORTS, type Brain } from "../model/brain";
import { BRAIN_HINT, EFFORT_WORDS, MODEL_WORDS, type ChoiceWords } from "./brainWords";

export type BrainBridge = Pick<Bridge, "brain" | "setBrain">;

interface ChoiceGroupProps<T extends string> {
  legend: string;
  choices: readonly T[];
  words: Record<T, ChoiceWords>;
  picked: T;
  hintId: string;
  onPick(choice: T): void;
}

function ChoiceGroup<T extends string>({ legend, choices, words, picked, hintId, onPick }: ChoiceGroupProps<T>) {
  const ids = useId();
  return (
    <fieldset className="settings-choice" aria-describedby={hintId}>
      <legend>{legend}</legend>
      {choices.map((each) => (
        <div key={each}>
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

export function BrainChoice({ bridge }: { bridge: BrainBridge }) {
  const hintId = useId();
  const [brain, setBrain] = useState<Brain | null>(null);
  const [failed, setFailed] = useState<string | null>(null);

  useEffect(() => {
    bridge.brain().then(setBrain, (why: unknown) => setFailed(messageOf(why)));
  }, [bridge]);

  const keep = (before: Brain, picked: Brain) => {
    setBrain(picked);
    bridge.setBrain(picked).then(
      () => setFailed(null),
      (why: unknown) => {
        setFailed(messageOf(why));
        setBrain(before);
      },
    );
  };

  return (
    <>
      {brain !== null && (
        <>
          <ChoiceGroup legend="Model" choices={CLAUDE_MODELS} words={MODEL_WORDS} picked={brain.model} hintId={hintId} onPick={(model) => keep(brain, { ...brain, model })} />
          <ChoiceGroup legend="Effort" choices={EFFORTS} words={EFFORT_WORDS} picked={brain.effort} hintId={hintId} onPick={(effort) => keep(brain, { ...brain, effort })} />
        </>
      )}
      <p id={hintId} className="settings-hint">
        {BRAIN_HINT}
      </p>
      {failed !== null && <p role="alert">{failed}</p>}
    </>
  );
}
