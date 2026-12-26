import { NumberField } from "./NumberField";
import { MAX_VELOCITY, MIN_VELOCITY } from "./pianoRoll/editing";

const WHOLE_NUMBER = /^\d+$/;

export interface VelocityFieldProps {
  velocity: number | null;
  revision: unknown;
  onChange(velocity: number): void;
}

export function VelocityField({ velocity, revision, onChange }: VelocityFieldProps) {
  return (
    <NumberField
      label="Velocity"
      value={velocity}
      placeholder="mixed"
      revision={revision}
      min={MIN_VELOCITY}
      max={MAX_VELOCITY}
      pattern={WHOLE_NUMBER}
      range={`${MIN_VELOCITY} to ${MAX_VELOCITY}`}
      size={5}
      onChange={onChange}
    />
  );
}
