import { asks, says } from "../../testing/scriptedProvider";
import { KEYS, song, sceneOf } from "../sceneParts";

const ASKED = "Make it look like a sunset.";
const COLOURS = "Sunset";
const SAID = "Done: Sunset, a plum dusk with an orange accent and pink notes.";

export const shows = "The song with Keys showing after asking Claude for a sunset: Sunset picked by name, its card (Keep, Put the old one back) under the answer and the window in its colours.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS), {
    scripts: [asks({ id: "preview-colours", name: "set_view", input: { colours: COLOURS } }), says(SAID)],
    opening: { type: "ask", question: ASKED, shows: SAID },
  });
