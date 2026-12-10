import type { MasterRowProps } from "./MasterRow";
import { curveSetsIt } from "./automation";
import type { LiveSlider } from "./useLiveSlider";

export const MASTER_NOT_CHANGED = "Could not change the master volume";

export function masterSlider(volume: number, byCurve: boolean, slider: LiveSlider): MasterRowProps {
  return {
    volume,
    setBy: byCurve ? curveSetsIt("The master volume") : undefined,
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
