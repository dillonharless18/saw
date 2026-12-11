import { FIRST_STEP_HINT } from "./firstStep";

export function FirstStepHint({ left }: { left: number }) {
  return (
    <div className="first-step" style={{ left }}>
      <p>{FIRST_STEP_HINT}</p>
    </div>
  );
}
