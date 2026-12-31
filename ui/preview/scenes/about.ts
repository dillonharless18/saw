import { KEYS, song, sceneOf } from "../sceneParts";

export const shows = "SAW ▸ About SAW over the song: the version, and under Licences each notice SAW ships, CMUdict's in full, then the third-party notices, one closed entry per crate and package.";

export const scene = (name: string) => sceneOf(name, song(KEYS), { opening: { type: "about" } });
