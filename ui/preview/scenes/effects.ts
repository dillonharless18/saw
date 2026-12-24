import { KEYS, song, sceneOf, EFFECTS_FOUND, KEYS_THROUGH_EFFECTS } from "../sceneParts";

export const shows = "The song with Keys showing, through three effects: two the scan found, the second switched off, and one missing.";

export const scene = (name: string) => sceneOf(name, song(KEYS, { tracks: KEYS_THROUGH_EFFECTS }), { plugins: EFFECTS_FOUND });
