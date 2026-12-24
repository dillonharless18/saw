import { KEYS, song, sceneOf, TAUGHT_PHRASE, SIXTEENTH_SECONDS } from "../sceneParts";
import type { FakeHit } from "../../testing/fakeBridge";

const NEXT_PHRASE: FakeHit[] = [
  ...[0, 6, 8].map((step) => ({ pad: "kick", seconds: 0.3 + step * SIXTEENTH_SECONDS, like: 0 })),
  ...[2, 10].map((step) => ({ pad: "closed hat", seconds: 0.3 + step * SIXTEENTH_SECONDS, like: 1 })),
  ...[4, 12].map((step) => ({ pad: "open hat", seconds: 0.3 + step * SIXTEENTH_SECONDS })),
];

export const shows = "The Teach Your Sounds window, opened from View ▸ Teach Your Sounds… and floating over the song: a phrase taught as four sounds (one renamed \"pencil tap\", two sharing the snare), shown as Track, Kit or Stacks. Record a Phrase, then Stop, teaches a second phrase whose kicks and hats join the sounds taught and adds one new sound, on the open hat.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS), {
    opening: { type: "teachSounds" },
    taughtSounds: TAUGHT_PHRASE,
    phraseWillTeach: NEXT_PHRASE,
  });
