import { KEYS, song, sceneOf, SOME_NOTES_KEPT_APART } from "../sceneParts";

export const shows = "The mixed song with Keys showing: Drums' notes kept off the other tracks and the others' notes kept off Vox Hook, so each head's Notes line shows both switches on and off.";

export const scene = (name: string) => sceneOf(name, song(KEYS, { tracks: SOME_NOTES_KEPT_APART }));
