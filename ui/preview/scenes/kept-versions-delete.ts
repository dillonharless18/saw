import { KEYS, song, sceneOf } from "../sceneParts";

export const shows = "File ▸ Kept Versions…, three versions kept, one that can't be read, asking before deleting the newest.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS), {
    opening: {
      type: "keptVersions",
      step: "delete",
      kept: [
        { id: "2026-12-30 11.44.02", name: "before the new chorus", kept: "Dec 30, 2026 at 11:44:02 AM", state: "named" },
        { id: "2026-12-29 18.10.40", name: "slower verse, Claude's bass line", kept: "Dec 29, 2026 at 6:10:40 PM", state: "named" },
        { id: "2026-12-28 09.02.11", name: null, kept: "Dec 28, 2026 at 9:02:11 AM", state: "damaged" },
      ],
    },
  });
