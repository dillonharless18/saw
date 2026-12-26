import { KEYS, song, sceneOf, TAUGHT_PHRASE, SIXTEENTH_SECONDS } from "../sceneParts";
import type { TakeHitView, TakeView } from "../../bridge";
import type { FakeHit } from "../../testing/fakeBridge";

const takeHit = (step: number, pad: string, colour: number | null, unclear = false): TakeHitView => ({
  seconds: step * SIXTEENTH_SECONDS,
  pad,
  sound: colour,
  colour,
  unclear,
});
const A_TAKE: Omit<TakeView, "taught"> = {
  track: "Drums",
  hits: [
    takeHit(0, "kick", 0),
    takeHit(2, "closed hat", 1),
    takeHit(4, "snare", 2),
    takeHit(5, "kick", 0, true),
    takeHit(6, "closed hat", 1),
    takeHit(8, "kick", 0),
    takeHit(10, "closed hat", 1),
    takeHit(12, "snare", 2),
    takeHit(13, "snare", 3, true),
    takeHit(14, "closed hat", 1),
  ],
};

const NEXT_PHRASE: FakeHit[] = [
  ...[0, 8].map((step) => ({ pad: "kick", seconds: 0.3 + step * SIXTEENTH_SECONDS, like: 0 })),
  ...[4, 12].map((step) => ({ pad: "snare", seconds: 0.3 + step * SIXTEENTH_SECONDS, like: 2 })),
];

export const shows = "The song after a beatbox take on Drums with two unclear hits: its nudge's Teach Your Sounds… opens the Teach Your Sounds window on the take, its ten hits on their drums, the unclear two with a dashed edge, above the sounds taught. Drag a hit to another drum, or right-click it, to teach it there; closing the window then asks whether to apply what was taught to the take. Record a Phrase, then Stop, under What you taught SAW adds a recording whose kicks and snares join the sounds taught.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS), {
    opening: { type: "takeNudge", take: A_TAKE },
    taughtSounds: TAUGHT_PHRASE,
    phraseWillTeach: NEXT_PHRASE,
  });
