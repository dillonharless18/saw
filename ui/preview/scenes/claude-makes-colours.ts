import { asks, says } from "../../testing/scriptedProvider";
import { KEYS, song, sceneOf } from "../sceneParts";

const ASKED = "Cream paper and a red pen.";
const COLOURS = "saw-theme:1:88:55:-20:25:100:255:n Red pen";
const SAID = "Done: cream paper, a red-pen accent and blue notes. SAW turned the red a little toward orange, away from its warning red.";

export const shows = "The song with Keys showing after asking Claude for cream paper and a red pen: \"Red pen\" made from a saw-theme: line, its card (Keep, Put the old one back, Save as…) and the window in its colours.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS), {
    scripts: [asks({ id: "preview-colours", name: "set_view", input: { colours: COLOURS } }), says(SAID)],
    opening: { type: "ask", question: ASKED, shows: SAID },
  });
