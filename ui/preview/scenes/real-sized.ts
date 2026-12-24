import { KEYS, song, sceneOf, PLAYING_MASTER, REAL_SIZED_BUSES, REAL_SIZED_LEVELS, REAL_SIZED_TRACKS } from "../sceneParts";

export const shows = "A project the size of the user's real ones in Write: twenty-five tracks and four buses, as if playing, Keys showing.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS, { tracks: REAL_SIZED_TRACKS, buses: REAL_SIZED_BUSES, masterVolume: 85 }), {
    opening: { type: "levels", levels: REAL_SIZED_LEVELS, master: PLAYING_MASTER, buses: [] },
  });
