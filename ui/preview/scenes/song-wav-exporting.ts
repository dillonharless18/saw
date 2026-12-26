import { KEYS, song, sceneOf } from "../sceneParts";

export const shows = "File ▸ Export Song as WAV… on a song never saved, while it renders: the notice names the file it is writing.";

export const scene = (name: string) => sceneOf(name, song(KEYS), { opening: { type: "fileMenu", item: "exportSongWav" } });
