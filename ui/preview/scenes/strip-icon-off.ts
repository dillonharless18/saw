import { KEYS, song, sceneOf } from "../sceneParts";

export const shows = "The song with Lyrics taken off the strip: Chat, Lens, Teach Your Sounds and the gear, Chat chosen.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS), { opening: { type: "strip", kept: [{ id: "chat", shown: true }, { id: "lyrics", shown: false }], customizing: false } });
