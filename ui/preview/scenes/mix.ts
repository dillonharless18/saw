import { BASS, song, MIXED_TRACKS, sceneOf } from "../sceneParts";

export const shows = "The song mixed: volumes and pans turned, Vox Hook muted, the master changed.";

export const scene = (name: string) => sceneOf(name, song(BASS, { tracks: MIXED_TRACKS, masterVolume: 85 }));
