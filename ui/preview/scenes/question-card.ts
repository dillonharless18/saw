import { asks, says } from "../../testing/scriptedProvider";
import { KEYS, song, CHORUS_ASKED, CHORUS_QUESTIONS, sceneOf } from "../sceneParts";

export const shows = "The song after asking Claude for more lift in the chorus: a card asking two questions, the first showing with three choices, the recommended one first, and an Other box. Answer to see the next.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS), {
    scripts: [asks(CHORUS_QUESTIONS), says("Done.")],
    opening: { type: "ask", question: CHORUS_ASKED, shows: "How should the chorus lift?" },
  });
