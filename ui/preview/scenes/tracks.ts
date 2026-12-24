import { KEYS, song, sceneOf } from "../sceneParts";

export const shows = "An eight-bar song in A minor with five tracks (Drums, Bass, Keys, Vox Hook, Pad); Keys showing.";

export const scene = (name: string) => sceneOf(name, song(KEYS));
