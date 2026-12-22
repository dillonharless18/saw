import { useId, useMemo } from "react";

import type { Bridge } from "../bridge";
import { CLAUDE_MODELS, EFFORTS, type Brain } from "../model/brain";
import { BRAIN_HINT, EFFORT_WORDS, MODEL_WORDS } from "./brainWords";
import { ChoiceGroup } from "./ChoiceGroup";
import { useKeptChoice, type KeptChoice } from "./useKeptChoice";

export type BrainBridge = Pick<Bridge, "brain" | "setBrain">;

export function BrainChoice({ bridge }: { bridge: BrainBridge }) {
  const hintId = useId();
  const kept = useMemo<KeptChoice<Brain>>(() => ({ read: () => bridge.brain(), write: (brain) => bridge.setBrain(brain) }), [bridge]);
  const { choice: brain, failed, pick } = useKeptChoice(kept);

  return (
    <div className="settings-group">
      {brain !== null && (
        <>
          <ChoiceGroup legend="Model" choices={CLAUDE_MODELS} words={MODEL_WORDS} picked={brain.model} hintId={hintId} onPick={(model) => pick(brain, { ...brain, model })} />
          <ChoiceGroup legend="Effort" choices={EFFORTS} words={EFFORT_WORDS} picked={brain.effort} hintId={hintId} onPick={(effort) => pick(brain, { ...brain, effort })} />
        </>
      )}
      <p id={hintId} className="settings-hint">
        {BRAIN_HINT}
      </p>
      {failed !== null && <p role="alert">{failed}</p>}
    </div>
  );
}
