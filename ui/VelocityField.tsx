// How hard the selected notes are played, edited in the header. One way of
// asking for a change of velocity; the keys are another, and both end in the
// same command.

import { NumberField } from "./NumberField";
import { MAX_VELOCITY, MIN_VELOCITY } from "./pianoRoll/editing";

const WHOLE_NUMBER = /^\d+$/;

export interface VelocityFieldProps {
  /** The velocity the selected notes share, or null if they differ. */
  velocity: number | null;
  /** Changes whenever the core has answered, so the field shows the real velocity again even if it did not change. */
  revision: unknown;
  /** Every selected note is to have this velocity. */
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
