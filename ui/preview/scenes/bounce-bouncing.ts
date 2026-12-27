import { KEYS, song, sceneOf } from "../sceneParts";

export const shows = "Bounce to Audio chosen for Keys, while it renders: the notice says which track is bouncing and the song is as it was.";

export const scene = (name: string) => sceneOf(name, song(KEYS), { opening: { type: "bounce", track: "Keys", finished: null } });
