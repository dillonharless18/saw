import { NumberField } from "./NumberField";

const MIN_TEMPO = 20;
const MAX_TEMPO = 300;
const UP_TO_TWO_DECIMALS = /^\d+(\.\d{1,2})?$/;

export interface TempoFieldProps {
  bpm: number;
  revision: unknown;
  onChange(bpm: number): void;
}

export function TempoField({ bpm, revision, onChange }: TempoFieldProps) {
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
      onChange={onChange}
    />
  );
}
