import {
  useEffect,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
  type MouseEvent as ReactMouseEvent,
} from "react";

import { nearestStep, percentAlong, stepForKey, stepUnderPointer, type StepRange } from "./sliderSteps";

export const SLIDER_END_INSET = 7;

export interface StepperProps {
  name: string;
  min: number;
  max: number;
  rest: number;
  value: number;
  readout(value: number): string;
  title(readout: string): string;
  setBy?(readout: string): string;
  onChange(value: number): Promise<void>;
  onDragStart?(): void;
  onDragEnd?(): void;
}

export interface SliderProps extends StepperProps {
  label?: string;
}

export interface Pointer {
  clientX: number;
  clientY: number;
}

export interface DragStart {
  stepAt(pointer: Pointer): number;
  first: number | null;
}

export type DragFrom = (event: ReactMouseEvent<HTMLDivElement>, range: StepRange, shown: number) => DragStart;

const PRIMARY_BUTTON = 0;
const PRIMARY_BUTTON_HELD = 1;

const opensAMenu = (event: ReactMouseEvent) => event.button !== PRIMARY_BUTTON || event.ctrlKey;

export function useStepper(props: StepperProps, dragFrom: DragFrom) {
  const { name, min, max, rest, value, readout, title, setBy } = props;
  const range = { min, max };
  const [pending, setPending] = useState<number | null>(null);
  const [held, setHeld] = useState(false);
  const dragging = useRef(false);
  const latestAsk = useRef<Promise<void> | null>(null);
  const endUnfinishedDrag = useRef<(() => void) | null>(null);
  const latestProps = useRef(props);
  latestProps.current = props;
  const setElsewhere = setBy !== undefined;
  const shown = setElsewhere ? nearestStep(range, value) : (pending ?? nearestStep(range, value));

  const showProjectOnceCaughtUp = () => {
    const ask = latestAsk.current;
    void ask?.then(() => {
      if (latestAsk.current === ask && !dragging.current) setPending(null);
    });
  };

  const put = (step: number) => {
    setPending(step);
    latestAsk.current = latestProps.current.onChange(step);
    showProjectOnceCaughtUp();
  };

  const followDrag = ({ stepAt, first }: DragStart) => {
    let last = first ?? shown;
    dragging.current = true;
    setHeld(true);
    latestProps.current.onDragStart?.();
    if (first !== null) put(first);

    const end = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
      window.removeEventListener("blur", end);
      endUnfinishedDrag.current = null;
      dragging.current = false;
      setHeld(false);
      latestProps.current.onDragEnd?.();
      showProjectOnceCaughtUp();
    };
    const onMove = (move: MouseEvent) => {
      const buttonCameUpUnseen = (move.buttons & PRIMARY_BUTTON_HELD) === 0;
      if (buttonCameUpUnseen) {
        end();
        return;
      }
      const now = stepAt(move);
      if (now === last) return;
      last = now;
      put(now);
    };
    const onUp = (up: MouseEvent) => {
      if (up.button === PRIMARY_BUTTON) end();
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    window.addEventListener("blur", end);
    endUnfinishedDrag.current = end;
  };

  const onMouseDown = (event: ReactMouseEvent<HTMLDivElement>) => {
    if (opensAMenu(event) || setElsewhere) return;
    event.preventDefault();
    endUnfinishedDrag.current?.();
    if (event.altKey) {
      put(rest);
      return;
    }
    followDrag(dragFrom(event, range, shown));
  };

  useEffect(() => () => endUnfinishedDrag.current?.(), []);
  useEffect(() => {
    if (setElsewhere) endUnfinishedDrag.current?.();
  }, [setElsewhere]);

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (setElsewhere) return;
    const to = stepForKey(range, shown, event);
    if (to === null) return;
    event.preventDefault();
    put(to);
  };

  const shownReadout = readout(shown);
  const along = percentAlong(range, shown);
  const sliderProps = {
    role: "slider",
    tabIndex: 0,
    "aria-label": name,
    "aria-valuemin": min,
    "aria-valuemax": max,
    "aria-valuenow": shown,
    "aria-valuetext": shownReadout,
    "aria-readonly": setElsewhere || undefined,
    title: held ? undefined : (setBy ?? title)(shownReadout),
    onMouseDown,
    onKeyDown,
  };
  return { setElsewhere, shownReadout, along, held, sliderProps };
}

const alongTheTravel: DragFrom = (event, range) => {
  const { left, width } = event.currentTarget.getBoundingClientRect();
  const travel = { left, width, endInset: SLIDER_END_INSET };
  const stepAt = ({ clientX }: Pointer) => stepUnderPointer(range, travel, clientX);
  return { stepAt, first: stepAt(event) };
};

export function Slider(props: SliderProps) {
  const { label } = props;
  const { setElsewhere, shownReadout, along, sliderProps } = useStepper(props, alongTheTravel);
  const filled = `${along}%`;

  const slider = (
    <div
      className={setElsewhere ? "slider slider-set-elsewhere" : "slider"}
      {...sliderProps}
      aria-orientation="horizontal"
      style={{ "--slider-end-inset": `${SLIDER_END_INSET}px` } as CSSProperties}
    >
      <div className="slider-travel">
        <div className="slider-rail">
          <div className="slider-fill" style={{ width: filled }} />
        </div>
        <div className="slider-thumb" style={{ left: filled }} />
      </div>
    </div>
  );

  if (label === undefined) return slider;
  return (
    <div className="labelled-slider">
      <span className="slider-label" aria-hidden="true">
        {label}
      </span>
      {slider}
      <span className="slider-readout" aria-hidden="true">
        {shownReadout}
      </span>
    </div>
  );
}
