import type { EditCommand, SoundSettings, TrackId } from "./bridge";
import type { LiveSlider } from "./useLiveSlider";

export const SOUND_NOT_SET = "Could not change the sound’s settings";

export interface SoundSettingsSends {
  onMove(trackId: TrackId, settings: SoundSettings): Promise<void>;
  onPut(trackId: TrackId, settings: SoundSettings | null): Promise<void>;
  onDragStart(): void;
  onDragEnd(): void;
}

export type EditOrSay = (command: EditCommand, refused: string) => Promise<unknown>;

export function soundSettingsSends(slider: LiveSlider, editOrSay: EditOrSay): SoundSettingsSends {
  return {
    onMove: (trackId, settings) =>
      slider.move({
        live: { type: "soundSettings", trackId, settings },
        step: { type: "setSoundSettings", trackId, settings },
        refused: SOUND_NOT_SET,
      }),
    onPut: async (trackId, settings) => {
      await editOrSay({ type: "setSoundSettings", trackId, settings }, SOUND_NOT_SET);
    },
    onDragStart: slider.onDragStart,
    onDragEnd: slider.onDragEnd,
  };
}
