import { asks, stalls } from "../../testing/scriptedProvider";
import { HOOK_TRACK, song, sceneOf } from "../sceneParts";

const STILL_WRITING = "I can see the mixer: the vocal sits a little low against the keys, so…";

export const shows = "Claude has looked at SAW's window and is still writing: the line saying it looked shows under the live reply.";

export const scene = (name: string) =>
  sceneOf(name, song(HOOK_TRACK), {
    scripts: [asks({ id: "preview-look", name: "look_at_window", input: {} }), stalls(STILL_WRITING)],
    opening: { type: "ask", question: "Does my mix look balanced?", shows: STILL_WRITING },
  });
