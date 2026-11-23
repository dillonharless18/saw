// A track's volume fader.

import {
  useEffect,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
  type MouseEvent as ReactMouseEvent,
} from "react";

/** A fader runs over this many steps, from silent at 0. */
const FADER_STEPS = 100;
/** How many steps an arrow key moves it with Shift held. */
const BIG_STEP = 10;
/**
 * Half the thumb's width, in pixels: the thumb's centre stops this far short
 * of each end of the fader, so that all of the thumb is inside it and takes
 * the press. (The style sheet's `--fader-end-inset` is set from this.)
 */
export const FADER_END_INSET = 7;

/** The nearest step there is to `wanted`. */
const toStep = (wanted: number) => Math.max(0, Math.min(FADER_STEPS, Math.round(wanted)));

interface FaderProps {
  /** Its name to assistive technology. */
  name: string;
  title: string;
  /** The position the project holds, 0 to `restVolume`. */
  volume: number;
  /** The top of the fader, where a track plays as written. */
  restVolume: number;
  /** Ask for this volume. Settles once the project holds the latest volume asked for. */
  onVolume(volume: number): Promise<void>;
}

/**
 * A track's volume: a track and a thumb of our own, not the browser's
 * slider, so that a press, a drag and letting go are all ours to follow.
 *
 * A press anywhere on it puts the thumb there, and the thumb then follows
 * the pointer wherever it goes until the button is let go. Option-click
 * puts it back to rest. It shows where it has been put at once, not what
 * the project last answered: the answers come a moment behind.
 */
export function Fader({ name, title, volume, restVolume, onVolume }: FaderProps) {
  // Where it has been put, in steps, until the project has caught up; then what the project holds.
  const [put, setPut] = useState<number | null>(null);
  // Whether the button is down on it. Kept as state too, for the tooltip, which would cover a held fader.
  const [held, setHeld] = useState(false);
  const dragging = useRef(false);
  const latestAsk = useRef<Promise<void> | null>(null);
  const endDrag = useRef<(() => void) | null>(null);
  const steps = put ?? toStep((volume / restVolume) * FADER_STEPS);

  /** Once the project has caught up and nothing is held, show what the project holds. */
  const followProjectWhenCaughtUp = () => {
    const ask = latestAsk.current;
    void ask?.then(() => {
      if (latestAsk.current === ask && !dragging.current) setPut(null);
    });
  };

  const putAt = (step: number) => {
    setPut(step);
    latestAsk.current = onVolume((step / FADER_STEPS) * restVolume);
    followProjectWhenCaughtUp();
  };

  const onMouseDown = (event: ReactMouseEvent<HTMLDivElement>) => {
    // Control-click is the other button on a Mac: it opens a menu, and its release is never seen.
    if (event.button !== 0 || event.ctrlKey) return;
    // The press is the fader's alone: it selects no text and takes the keyboard from nothing.
    event.preventDefault();
    // A drag whose end was never seen gives way to this one.
    endDrag.current?.();
    if (event.altKey) {
      putAt(FADER_STEPS);
      return;
    }
    const { left, width } = event.currentTarget.getBoundingClientRect();
    const travel = width - 2 * FADER_END_INSET;
    const stepAt = (clientX: number) =>
      toStep(travel > 0 ? ((clientX - left - FADER_END_INSET) / travel) * FADER_STEPS : 0);
    let last = stepAt(event.clientX);
    putAt(last);

    dragging.current = true;
    setHeld(true);
    const end = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
      window.removeEventListener("blur", end);
      endDrag.current = null;
      dragging.current = false;
      setHeld(false);
      followProjectWhenCaughtUp();
    };
    const onMove = (move: MouseEvent) => {
      // The button came up where it could not be seen (over a menu, in another app): the drag is over.
      if ((move.buttons & 1) === 0) {
        end();
        return;
      }
      const now = stepAt(move.clientX);
      if (now === last) return;
      last = now;
      putAt(now);
    };
    const onUp = (up: MouseEvent) => {
      if (up.button === 0) end();
    };
    // On the window, so the drag is followed, and its end noticed, wherever the pointer goes.
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    window.addEventListener("blur", end);
    endDrag.current = end;
  };

  // A fader taken away mid-drag (its track deleted) lets go of the window.
  useEffect(() => () => endDrag.current?.(), []);

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const by = event.shiftKey ? BIG_STEP : 1;
    const to: Record<string, number> = {
      ArrowUp: steps + by,
      ArrowRight: steps + by,
      ArrowDown: steps - by,
      ArrowLeft: steps - by,
      Home: 0,
      End: FADER_STEPS,
    };
    if (!(event.key in to) || event.metaKey || event.ctrlKey || event.altKey) return;
    event.preventDefault();
    putAt(toStep(to[event.key]));
  };

  return (
    <div
      className="track-fader"
      role="slider"
      tabIndex={0}
      aria-label={name}
      aria-valuemin={0}
      aria-valuemax={FADER_STEPS}
      aria-valuenow={steps}
      aria-valuetext={`${steps}%`}
      aria-orientation="horizontal"
      title={held ? undefined : title}
      style={{ "--fader-end-inset": `${FADER_END_INSET}px` } as CSSProperties}
      onMouseDown={onMouseDown}
      onKeyDown={onKeyDown}
    >
      <div className="track-fader-travel">
        <div className="track-fader-rail">
          <div className="track-fader-fill" style={{ width: `${steps}%` }} />
        </div>
        <div className="track-fader-thumb" style={{ left: `${steps}%` }} />
      </div>
    </div>
  );
}
