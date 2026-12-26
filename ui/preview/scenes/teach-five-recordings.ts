import { KEYS, song, sceneOf, SIXTEENTH_SECONDS } from "../sceneParts";
import type { TaughtHitView, TaughtSoundView } from "../../bridge";
import type { FakeHit } from "../../testing/fakeBridge";

const at = (recording: number, steps: number[]): TaughtHitView[] => steps.map((step) => ({ phrase: recording, seconds: 0.4 + step * SIXTEENTH_SECONDS }));

const FIVE_RECORDINGS: TaughtSoundView[] = [
  { id: 0, pad: "kick", colour: 0, name: null, hits: [...at(0, [0, 6, 8]), ...at(1, [0, 8]), ...at(2, [0, 3, 8, 11]), ...at(3, [0, 8]), ...at(4, [0, 6, 10])] },
  { id: 1, pad: "closed hat", colour: 1, name: null, hits: [...at(0, [2, 10]), ...at(1, [2, 6, 10, 14]), ...at(3, [2, 4, 6, 10, 12, 14]), ...at(4, [2, 14])] },
  { id: 2, pad: "snare", colour: 2, name: null, hits: [...at(0, [4, 12]), ...at(2, [4, 12]), ...at(4, [4, 12])] },
  { id: 3, pad: "snare", colour: 3, name: "pencil tap", hits: at(2, [14, 15]) },
  { id: 4, pad: "open hat", colour: 4, name: null, hits: at(3, [15]) },
];

const NEXT_PHRASE: FakeHit[] = [
  ...[0, 6, 8].map((step) => ({ pad: "kick", seconds: 0.3 + step * SIXTEENTH_SECONDS, like: 0 })),
  ...[2, 10].map((step) => ({ pad: "closed hat", seconds: 0.3 + step * SIXTEENTH_SECONDS, like: 1 })),
  ...[4, 12].map((step) => ({ pad: "clap", seconds: 0.3 + step * SIXTEENTH_SECONDS })),
];

export const shows =
  "The Teach Your Sounds window with five recordings taught: the newest by itself, the four earlier ones folded under it, each with its hit count. Record a Phrase, then Stop, adds a sixth whose kicks and hats join the sounds taught and whose claps make a new sound.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS), {
    opening: { type: "teachSounds" },
    taughtSounds: FIVE_RECORDINGS,
    phraseWillTeach: NEXT_PHRASE,
  });
