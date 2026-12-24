import { asks, says } from "../../testing/scriptedProvider";
import { KEYS, song, sceneOf } from "../sceneParts";

const ASKED = "Make it look like a sunrise.";
const COLOURS = "Sunrise";
const SAID = "SAW has no theme called Sunrise. Shall I make one, pale gold with a coral accent?";

export const shows = "The song with Keys showing after asking Claude for a sunrise, a theme SAW does not have: Claude's reply after the refusal, no card, the colours unchanged.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS), {
    scripts: [asks({ id: "preview-colours", name: "set_view", input: { colours: COLOURS } }), says(SAID)],
    opening: { type: "ask", question: ASKED, shows: SAID },
  });
