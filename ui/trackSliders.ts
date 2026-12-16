import type { LiveSlider } from "./useLiveSlider";

export const PAN_NOT_CHANGED = "Could not pan the track";

export interface TrackSliders {
  onPan(trackId: number, pan: number): Promise<void>;
  onDragStart(): void;
  onDragEnd(): void;
}

export function trackSliders(slider: LiveSlider): TrackSliders {
  return {
    onPan: (trackId, pan) =>
      slider.move({
        live: { type: "trackPan", trackId, pan },
        step: { type: "setTrackPan", trackId, pan },
        refused: PAN_NOT_CHANGED,
      }),
    onDragStart: slider.onDragStart,
    onDragEnd: slider.onDragEnd,
  };
}
