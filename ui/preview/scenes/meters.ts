import { BASS, song, MIXED_TRACKS, sceneOf, PLAYING_LEVELS, PLAYING_MASTER } from "../sceneParts";

export const shows = "The mixed song as if playing: each track's level meter still at one moment, Drums clipping, muted Vox Hook silent.";

export const scene = (name: string) =>
  sceneOf(name, song(BASS, { tracks: MIXED_TRACKS, masterVolume: 85 }), {
    opening: { type: "levels", levels: PLAYING_LEVELS, master: PLAYING_MASTER },
  });
