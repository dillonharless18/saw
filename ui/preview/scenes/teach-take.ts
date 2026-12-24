import { KEYS, song, sceneOf, TAUGHT_PHRASE, A_TAKE } from "../sceneParts";

export const shows = "The song after a beatbox take on Drums with two unclear hits: its nudge's Teach Your Sounds… opens the Teach Your Sounds window on the take, its ten hits on their drums, the unclear two with a dashed edge, above the sounds taught. Drag a hit to another drum, or right-click it, to teach it there; closing the window then asks whether to apply what was taught to the take.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS), {
    opening: { type: "takeNudge", take: A_TAKE },
    taughtSounds: TAUGHT_PHRASE,
  });
