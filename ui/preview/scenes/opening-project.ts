import { KEYS, song, sceneOf } from "../sceneParts";

export const shows = "File ▸ Open on the song, with “totoro house” held opening: the loading screen over the window, its name, a bar at 3 of 10 plugins started, and Open's words. Nothing behind it can be clicked or keyed.";

export const scene = (name: string) => sceneOf(name, song(KEYS), { opening: { type: "projectOpening", opening: { name: "totoro house", started: 3, of: 10 } } });
