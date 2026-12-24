import { BASS, song, sceneOf, EFFECTS_FOUND, SAWS_REVERB_FOUND, SAWS_FILTER_FOUND, KEYS_THROUGH_SAWS_FILTER } from "../sceneParts";

export const shows = "The song in Mix with SAW's Filter on Keys, its small window opened from the slot.";

export const scene = (name: string) =>
  sceneOf(name, song(BASS, { tracks: KEYS_THROUGH_SAWS_FILTER, masterVolume: 85, arrangement: "mix" }), {
    plugins: { ...EFFECTS_FOUND, effects: [SAWS_REVERB_FOUND, SAWS_FILTER_FOUND, ...EFFECTS_FOUND.effects] },
    opening: { type: "drawnEffect", strip: "Keys", effect: "Filter" },
  });
