import { NumberField } from "./NumberField";
import type { TempoNudge } from "./tempoNudge";

const MIN_TEMPO = 20;
const MAX_TEMPO = 300;
const UP_TO_TWO_DECIMALS = /^\d+(\.\d{1,2})?$/;

const A_PRESS_MOVES_IT_BY_BPM = 1;

export interface TempoFieldProps {
  bpm: number;
  revision: unknown;
  onChange(bpm: number): void;
  nudge: TempoNudge;
}

export function TempoField({ bpm, revision, onChange, nudge }: TempoFieldProps) {
  return (
    <NumberField
      label="Tempo"
      value={bpm}
      revision={revision}
      min={MIN_TEMPO}
      max={MAX_TEMPO}
      pattern={UP_TO_TWO_DECIMALS}
      range={`${MIN_TEMPO} to ${MAX_TEMPO} bpm, with up to 2 decimal places`}
      size={6}
      unit="bpm"
      step={A_PRESS_MOVES_IT_BY_BPM}
      onChange={onChange}
      onStep={nudge.onStep}
      onStepsEnd={nudge.onStepsEnd}
    />
  );
}
