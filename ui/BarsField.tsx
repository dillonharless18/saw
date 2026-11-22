// The project's length in bars, edited in the header.

import { NumberField } from "./NumberField";

/** The longest a project can be, as in the core. */
const MAX_BARS = 999;
const WHOLE_NUMBER = /^\d+$/;

export interface BarsFieldProps {
  /** The project's current length. */
  bars: number;
  /** Changes whenever the core has answered, so the field shows the real length again even if it did not change. */
  revision: unknown;
  onChange(bars: number): void;
}

export function BarsField({ bars, revision, onChange }: BarsFieldProps) {
  return (
    <NumberField
      label="Bars"
      value={bars}
      revision={revision}
      min={1}
      max={MAX_BARS}
      pattern={WHOLE_NUMBER}
      range={`1 to ${MAX_BARS} bars`}
      size={3}
      onChange={onChange}
    />
  );
}
