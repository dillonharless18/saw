import type { ReverbRowProps } from "./ReverbRow";
import type { LiveSlider } from "./useLiveSlider";

export const REVERB_NOT_CHANGED = "Could not change the reverb";

export function reverbSliders(size: number, mix: number, slider: LiveSlider): ReverbRowProps {
  return {
    size,
    mix,
    onReverb: (part, percent) =>
      slider.move({
        live: { type: "reverb", part, percent },
        step: { type: "setReverb", part, percent },
        refused: REVERB_NOT_CHANGED,
      }),
    onDragStart: slider.onDragStart,
    onDragEnd: slider.onDragEnd,
  };
}
