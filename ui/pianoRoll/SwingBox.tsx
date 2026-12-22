import { useState } from "react";

import type { Tick } from "../bridge";
import { isComposing } from "../keyPress";
import { STEP_WORDS } from "../model/tone";
import { SWING_RANGE_WORDS, SWING_STEPS_WORDS, swingPercentTyped, swingStart, swingStepName, swingWithin, type ToneSwingKept } from "./swing";

export interface SwingBoxProps {
  grid: Tick;
  percent: number;
  tone: ToneSwingKept | null;
  onSwing(percent: number): void;
  onToneSwing(on: boolean): void;
  onClose(): void;
}

function ToneSwitch({ tone, onSwitch }: { tone: ToneSwingKept; onSwitch(on: boolean): void }) {
  if (tone.swing === null) return null;
  return (
    <span className="swing-tone">
      <label>
        <input type="checkbox" checked={tone.swingOn} onChange={(event) => onSwitch(event.target.checked)} />
        Start from the tone's swing
      </label>{" "}
      <span className="swing-hint">
        The tone swings {STEP_WORDS[tone.swing.step]} at {swingWithin(tone.swing.percent)}%.
      </span>
    </span>
  );
}

function hint(step: string | null, percent: number | null): string {
  if (step === null) return `Swing plays every second ${SWING_STEPS_WORDS} late: set the Grid to ${SWING_STEPS_WORDS} first.`;
  if (percent === null) return `A whole percent from ${SWING_RANGE_WORDS}; 67 is close to triplets.`;
  return `Every second ${step} moves to ${percent}% of its pair; ${SWING_RANGE_WORDS}.`;
}

export function SwingBox({ grid, percent, tone, onSwing, onToneSwing, onClose }: SwingBoxProps) {
  const [typed, setTyped] = useState(String(percent));
  const step = swingStepName(grid);
  const chosen = swingPercentTyped(typed);
  const ready = step !== null && chosen !== null;
  const swing = () => {
    if (ready) onSwing(chosen);
  };
  const switchTone = (on: boolean) => {
    if (tone === null) return;
    setTyped(String(swingStart({ ...tone, swingOn: on }, percent)));
    onToneSwing(on);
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
      {tone && <ToneSwitch tone={tone} onSwitch={switchTone} />}
      <button type="button" disabled={!ready} onClick={swing}>
        Swing
      </button>
      <button type="button" onClick={onClose}>
        Cancel
      </button>
    </div>
  );
}
