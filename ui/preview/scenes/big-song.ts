import { KEYS, song, sceneOf, BIG_SONG_TRACKS, BIG_SONG_NOTES } from "../sceneParts";

export const shows = "The song map scene's five tracks twenty times over, a hundred tracks with their notes, for timing clicks on a large project.";

export const scene = (name: string) => sceneOf(name, song(KEYS, { tracks: BIG_SONG_TRACKS, notes: BIG_SONG_NOTES, clipsShown: true }));
