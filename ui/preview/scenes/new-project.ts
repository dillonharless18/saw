import { KEYS, song, sceneOf } from "../sceneParts";

export const shows = "The New project dialog, opened from the File menu, over the song.";

export const scene = (name: string) => sceneOf(name, song(KEYS), { opening: { type: "fileMenu", item: "new" } });
