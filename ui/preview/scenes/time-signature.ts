import { asks, says } from "../../testing/scriptedProvider";
import { HOOK_TRACK, setProject, song, sceneOf } from "../sceneParts";

const ASKED = "Make it a waltz: put it in 3/4.";
const SAID = "It's in 3/4 now. Nothing moved: the bars are counted afresh round the same notes.";

export const shows = "The song with Vox Hook showing after asking Claude for 3/4: the toolbar's Time signature reads 3/4, the ruler counts bars of three beats round the same notes, and a \"Project changed\" card says nothing moved.";

export const scene = (name: string) =>
  sceneOf(name, song(HOOK_TRACK), {
    scripts: [asks(setProject("preview-meter", { time_signature: "3/4" })), says(SAID)],
    opening: { type: "ask", question: ASKED, shows: SAID },
  });
