import { NumberField } from "./NumberField";

const MAX_BARS = 999;
const WHOLE_NUMBER = /^\d+$/;

export interface BarsFieldProps {
  bars: number;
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
      size={4}
      onChange={onChange}
    />
  );
}
