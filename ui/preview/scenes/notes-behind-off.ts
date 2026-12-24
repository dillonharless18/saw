import { KEYS, song, sceneOf, SOME_NOTES_KEPT_APART } from "../sceneParts";

export const shows = "The same with Show other tracks off: each head's two switches marked as having no effect, an on one with a dashed edge.";

export const scene = (name: string) => sceneOf(name, song(KEYS, { tracks: SOME_NOTES_KEPT_APART, othersShown: false }));
