import { stalls } from "../../testing/scriptedProvider";
import { HOOK_TRACK, song, sceneOf } from "../sceneParts";

const STILL_THINKING = "Let me read bars 5 to 8 of Vox Hook first…";

export const shows = "Claude part-way through a reply, with Stop showing.";

export const scene = (name: string) =>
  sceneOf(name, song(HOOK_TRACK), {
    scripts: [stalls(STILL_THINKING)],
    opening: { type: "ask", question: "Make the hook answer itself in bar 7.", shows: STILL_THINKING },
  });
