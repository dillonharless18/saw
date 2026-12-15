import type { CSSProperties, ReactNode } from "react";

import { FADER_SCALE, decibelsInWords, decibelsOfTheFader } from "./faderDecibels";
import { SLIDER_END_INSET, useStepper, type DragFrom, type Pointer } from "./Slider";
import { stepUnderPointerUp } from "./sliderSteps";

const FADER_STEPS = 100;

const alongTheUprightTravel: DragFrom = (event, range) => {
  const { top, height } = event.currentTarget.getBoundingClientRect();
  const travel = { top, height, endInset: SLIDER_END_INSET };
  const stepAt = ({ clientY }: Pointer) => stepUnderPointerUp(range, travel, clientY);
  return { stepAt, first: stepAt(event) };
};

const stepsInDecibels = (steps: number) => decibelsInWords(decibelsOfTheFader(steps, FADER_STEPS));

interface UprightFaderProps {
  name: string;
  title(readout: string): string;
  setBy?(readout: string): string;
  volume: number;
  restVolume: number;
  meter?: ReactNode;
  onVolume(volume: number): Promise<void>;
  onDragStart?(): void;
  onDragEnd?(): void;
}

function FaderScale() {
  return (
    <div className="fader-scale" aria-hidden="true">
      {FADER_SCALE.map((mark) => (
        <span key={mark.words} className="fader-scale-mark" style={{ "--place": mark.place / 100 } as CSSProperties}>
          {mark.words}
        </span>
      ))}
    </div>
  );
}

export function UprightFader({ volume, restVolume, meter, onVolume, ...props }: UprightFaderProps) {
  const stepper = {
    ...props,
    min: 0,
    max: FADER_STEPS,
    rest: FADER_STEPS,
    value: (volume / restVolume) * FADER_STEPS,
    readout: stepsInDecibels,
    onChange: (steps: number) => onVolume((steps / FADER_STEPS) * restVolume),
  };
  const { setElsewhere, shownReadout, along, sliderProps } = useStepper(stepper, alongTheUprightTravel);
  const filled = `${along}%`;
  return (
    <div className="strip-fader" style={{ "--slider-end-inset": `${SLIDER_END_INSET}px` } as CSSProperties}>
      <div className="fader-zone">
        <FaderScale />
        <div className={setElsewhere ? "upright-fader slider-set-elsewhere" : "upright-fader"} {...sliderProps} aria-orientation="vertical">
          <div className="upright-fader-travel">
            <div className="upright-fader-rail">
              <div className="upright-fader-fill" style={{ height: filled }} />
            </div>
            <div className="upright-fader-thumb" style={{ bottom: filled }} />
          </div>
        </div>
        {meter}
      </div>
      <div className="fader-decibels" aria-hidden="true">
        {shownReadout}
      </div>
    </div>
  );
}
