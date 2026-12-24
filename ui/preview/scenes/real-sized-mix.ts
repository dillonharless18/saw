import { KEYS, song, sceneOf, PLAYING_MASTER, REAL_SIZED_BUSES, REAL_SIZED_LEVELS, REAL_SIZED_TRACKS } from "../sceneParts";

export const shows = "The real-sized project in Mix: twenty-five tracks and four buses, as if playing.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS, { tracks: REAL_SIZED_TRACKS, buses: REAL_SIZED_BUSES, masterVolume: 85, arrangement: "mix" }), {
    opening: { type: "levels", levels: REAL_SIZED_LEVELS, master: PLAYING_MASTER, buses: [] },
  });
