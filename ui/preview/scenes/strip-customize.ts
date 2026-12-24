import { KEYS, song, sceneOf } from "../sceneParts";

export const shows = "View ▸ Customize Strip… over the song: every icon ticked, Top and Foot, each with its key, its Move buttons and Restore Defaults.";

export const scene = (name: string) => sceneOf(name, song(KEYS), { opening: { type: "strip", kept: [], customizing: true } });
