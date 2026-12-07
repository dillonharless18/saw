import type { MasterRowProps } from "./MasterRow";
import type { LiveSlider } from "./useLiveSlider";

export const MASTER_NOT_CHANGED = "Could not change the master volume";

export function masterSlider(volume: number, slider: LiveSlider): MasterRowProps {
  return {
    volume,
    onVolume: (percent) =>
      slider.move({
        live: { type: "masterVolume", percent },
        step: { type: "setMasterVolume", percent },
        refused: MASTER_NOT_CHANGED,
      }),
    onDragStart: slider.onDragStart,
    onDragEnd: slider.onDragEnd,
  };
}
