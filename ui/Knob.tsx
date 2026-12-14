import { useState } from "react";

import { stepAfterDrag } from "./sliderSteps";
import { useStepper, type DragFrom, type Pointer, type StepperProps } from "./Slider";

export type KnobArc = "fromCentre" | "fromStart";

interface KnobProps extends StepperProps {
  label: string;
  arc: KnobArc;
}

const SWEEP_DEGREES = 270;
const START_DEGREES = -SWEEP_DEGREES / 2;
const RADIUS = 8;
const CENTRE = 11;

const upAndDown: DragFrom = (event, range, shown) => ({
  stepAt: ({ clientY }: Pointer) => stepAfterDrag(range, shown, event.clientY - clientY),
  first: null,
});

const angleAt = (percent: number) => START_DEGREES + (SWEEP_DEGREES * percent) / 100;

function pointAt(degrees: number, radius: number) {
  const radians = (degrees * Math.PI) / 180;
  return { x: CENTRE + radius * Math.sin(radians), y: CENTRE - radius * Math.cos(radians) };
}

function arcPath(fromDegrees: number, toDegrees: number) {
  const [low, high] = fromDegrees <= toDegrees ? [fromDegrees, toDegrees] : [toDegrees, fromDegrees];
  const start = pointAt(low, RADIUS);
  const end = pointAt(high, RADIUS);
  const large = high - low > 180 ? 1 : 0;
  return `M ${start.x} ${start.y} A ${RADIUS} ${RADIUS} 0 ${large} 1 ${end.x} ${end.y}`;
}

const knobCaption = (label: string, readout: string, touched: boolean) => (touched ? readout : label);

export function Knob(props: KnobProps) {
  const { setElsewhere, shownReadout, along, held, sliderProps } = useStepper(props, upAndDown);
  const [pointedAt, setPointedAt] = useState(false);
  const [focused, setFocused] = useState(false);
  const at = angleAt(along);
  const from = props.arc === "fromCentre" ? 0 : START_DEGREES;
  const tip = pointAt(at, RADIUS - 3);
  return (
    <div className="labelled-knob" onMouseEnter={() => setPointedAt(true)} onMouseLeave={() => setPointedAt(false)}>
      <span className="knob-label" aria-hidden="true">
        {knobCaption(props.label, shownReadout, held || pointedAt || focused)}
      </span>
      <div
        className={setElsewhere ? "knob slider-set-elsewhere" : "knob"}
        {...sliderProps}
        aria-orientation="vertical"
        onFocus={() => setFocused(true)}
        onBlur={() => setFocused(false)}
      >
        <svg viewBox="0 0 22 22" aria-hidden="true" focusable="false">
          <path className="knob-track" d={arcPath(START_DEGREES, -START_DEGREES)} />
          {at !== from && <path className="knob-value" d={arcPath(from, at)} />}
          <line className="knob-pointer" x1={CENTRE} y1={CENTRE} x2={tip.x} y2={tip.y} />
        </svg>
      </div>
    </div>
  );
}
