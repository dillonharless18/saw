import { BASS, song, sceneOf, THREE_TRACKS, THREE_TRACKS_NOTES } from "../sceneParts";

export const shows = "A short list in Write: three tracks and no buses, so the list has room to spare.";

export const scene = (name: string) => sceneOf(name, song(BASS, { tracks: THREE_TRACKS, notes: THREE_TRACKS_NOTES, masterVolume: 85 }));
