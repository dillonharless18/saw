import { useState } from "react";

import type { Tick } from "../bridge";
import { isComposing } from "../keyPress";
import { SWING_RANGE_WORDS, SWING_STEPS_WORDS, swingPercentTyped, swingStepName } from "./swing";

export interface SwingBoxProps {
  grid: Tick;
  percent: number;
  onSwing(percent: number): void;
  onClose(): void;
}

function hint(step: string | null, percent: number | null): string {
  if (step === null) return `Swing plays every second ${SWING_STEPS_WORDS} late: set the Grid to ${SWING_STEPS_WORDS} first.`;
  if (percent === null) return `A whole percent from ${SWING_RANGE_WORDS}; 67 is close to triplets.`;
  return `Every second ${step} moves to ${percent}% of its pair; ${SWING_RANGE_WORDS}.`;
}

export function SwingBox({ grid, percent, onSwing, onClose }: SwingBoxProps) {
  const [typed, setTyped] = useState(String(percent));
  const step = swingStepName(grid);
  const chosen = swingPercentTyped(typed);
  const ready = step !== null && chosen !== null;
  const swing = () => {
    if (ready) onSwing(chosen);
  };
  return (
    <div className="swing-box" role="dialog" aria-label="Swing">
      <label>
        Swing{" "}
        <input
          aria-label="Swing percent"
          autoFocus
          inputMode="numeric"
          size={3}
          value={typed}
          onFocus={(event) => event.currentTarget.select()}
          onChange={(event) => setTyped(event.target.value)}
          onKeyDown={(event) => {
            if (isComposing(event)) return;
            if (event.key === "Enter") swing();
            else if (event.key === "Escape") onClose();
          }}
        />
        %
      </label>
      <span className="swing-hint">{hint(step, chosen)}</span>
      <button type="button" disabled={!ready} onClick={swing}>
        Swing
      </button>
      <button type="button" onClick={onClose}>
        Cancel
      </button>
    </div>
  );
}
