import { KEYS, song, MIXED_TRACKS, sceneOf, MASTER_THROUGH_EFFECTS, MASTER_EFFECTS_FOUND } from "../sceneParts";

export const shows = "The same master effects in Write: listed under the Master row's volume at the foot of the track list, with its Effects… menu.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS, { tracks: MIXED_TRACKS, masterVolume: 85, ...MASTER_THROUGH_EFFECTS }), { plugins: MASTER_EFFECTS_FOUND });
