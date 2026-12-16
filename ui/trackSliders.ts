import type { LiveSlider } from "./useLiveSlider";

export const PAN_NOT_CHANGED = "Could not pan the track";
export const REVERB_SEND_NOT_CHANGED = "Could not change the track\u2019s reverb send";

export interface TrackSliders {
  onPan(trackId: number, pan: number): Promise<void>;
  onReverbSend(trackId: number, send: number): Promise<void>;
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
    onReverbSend: (trackId, send) =>
      slider.move({
        live: { type: "trackSend", trackId, send },
        step: { type: "setTrackSend", trackId, send },
        refused: REVERB_SEND_NOT_CHANGED,
      }),
    onDragStart: slider.onDragStart,
    onDragEnd: slider.onDragEnd,
  };
}
