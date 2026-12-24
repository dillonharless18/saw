import { KEYS, song, sceneOf } from "../sceneParts";

export const shows = "Customize Strip with Lyrics taken off and Lens moved to the top: the sheet says how Lyrics still opens, and the strip behind it shows the change.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS), {
    opening: {
      type: "strip",
      kept: [
        { id: "lens", shown: true },
        { id: "chat", shown: true },
        { id: "lyrics", shown: false },
        { id: "teachSounds", shown: true },
        { id: "settings", shown: true },
      ],
      customizing: true,
    },
  });
