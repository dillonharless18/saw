// The project's tempo in beats a minute, edited in the header.

import { NumberField } from "./NumberField";

/** The slowest and fastest a project can play, as in the core. */
const MIN_TEMPO = 20;
const MAX_TEMPO = 300;
/** A whole number, or one with up to two decimal places. */
const TEMPO = /^\d+(\.\d{1,2})?$/;

export interface TempoFieldProps {
  /** The project's current tempo. */
  bpm: number;
  /** Changes whenever the core has answered, so the field shows the real tempo again even if it did not change. */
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
      pattern={TEMPO}
      range={`${MIN_TEMPO} to ${MAX_TEMPO} bpm, with up to 2 decimal places`}
      size={6}
      unit="bpm"
      onChange={onChange}
    />
  );
}
