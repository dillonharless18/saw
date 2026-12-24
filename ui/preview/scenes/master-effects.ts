import { BASS, song, sceneOf, MASTER_THROUGH_EFFECTS, MASTER_EFFECTS_FOUND, MIXED_THROUGH_EFFECTS, PLAYING_LEVELS, PLAYING_MASTER } from "../sceneParts";

export const shows = "The mixed song in Mix, as if playing, with the Master strip through three effects: two the scan found, the second switched off, and one missing.";

export const scene = (name: string) =>
  sceneOf(name, song(BASS, { tracks: MIXED_THROUGH_EFFECTS, masterVolume: 85, ...MASTER_THROUGH_EFFECTS, arrangement: "mix" }), {
    plugins: MASTER_EFFECTS_FOUND,
    opening: { type: "levels", levels: PLAYING_LEVELS, master: PLAYING_MASTER },
  });
