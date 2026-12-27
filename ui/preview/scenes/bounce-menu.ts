import { KEYS, song, sceneOf } from "../sceneParts";

export const shows = "A track's menu, right-clicked on Keys: Bounce to Audio after the export, before the notes switches and colours.";

export const scene = (name: string) => sceneOf(name, song(KEYS), { opening: { type: "trackMenu", track: "Keys" } });
