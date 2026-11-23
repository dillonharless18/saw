// A track's volume fader.

import { useState } from "react";

/** A fader runs over this many steps, from silent at 0. */
const FADER_STEPS = 100;

interface FaderProps {
  /** Its name to assistive technology. */
  name: string;
  title: string;
  /** The position the project holds, 0 to `restVolume`. */
  volume: number;
  /** The top of the fader, where a track plays as written. */
  restVolume: number;
  onVolume(volume: number): void;
}

/**
 * A track's volume. While it is being dragged it shows where it has been
 * dragged to, not what the core last answered: the answers come a moment
 * behind, and following them would make the thumb stutter.
 */
export function Fader({ name, title, volume, restVolume, onVolume }: FaderProps) {
  const [dragged, setDragged] = useState<number | null>(null);
  const toSteps = (position: number) => Math.round((position / restVolume) * FADER_STEPS);
  return (
    <input
      type="range"
      className="track-fader"
      aria-label={name}
      title={title}
      min={0}
      max={FADER_STEPS}
      value={dragged ?? toSteps(volume)}
      onChange={(event) => {
        const steps = Number(event.target.value);
        setDragged(steps);
        onVolume((steps / FADER_STEPS) * restVolume);
      }}
      onDoubleClick={() => {
        setDragged(null);
        onVolume(restVolume);
      }}
      // Held from the press, so that letting go is noticed wherever the pointer has got to.
      onPointerDown={(event) => event.currentTarget.setPointerCapture?.(event.pointerId)}
      // Let go with the pointer, it shows what the project holds again and gives the keyboard back to the app.
      onPointerUp={(event) => {
        setDragged(null);
        event.currentTarget.blur();
      }}
      onBlur={() => setDragged(null)}
    />
  );
}
