import { useEffect, useId, useState } from "react";

import type { Bridge } from "../bridge";
import { messageOf } from "../errors";
import { CLAUDE_MODELS, EFFORTS, type Brain } from "../model/brain";
import { BRAIN_HINT, EFFORT_WORDS, MODEL_WORDS } from "./brainWords";
import { ChoiceGroup } from "./ChoiceGroup";

export type BrainBridge = Pick<Bridge, "brain" | "setBrain">;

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
