import { says } from "../../testing/scriptedProvider";
import { anExample, aReading, drumsAt } from "../../testing/toneFixture";
import { KEYS, song, sceneOf } from "../sceneParts";

const TONE_READ = aReading({
  examples: 4,
  tempo: [
    { bpm: 92.5, group: 0, fold: "asRead", examples: [0, 1, 2], drums: drumsAt(16, [0, 1, 2, 3]) },
    { bpm: 46.3, group: 0, fold: "half", examples: [0, 1, 2], drums: drumsAt(16, [0, 1, 2, 3]) },
    { bpm: 185, group: 0, fold: "double", examples: [0, 1, 2], drums: null },
    { bpm: 140, group: 1, fold: "asRead", examples: [3], drums: null },
    { bpm: 70, group: 1, fold: "half", examples: [3], drums: null },
    { bpm: 280, group: 1, fold: "double", examples: [3], drums: null },
  ],
  tempoSelected: 0,
  key: [
    { root: 9, minor: true, examples: [0, 1], strength: 1.6, relativeRoot: 0 },
    { root: 0, minor: false, examples: [2, 3], strength: 1.3, relativeRoot: 9 },
  ],
  keySelected: null,
  swing: [{ step: "1/16", percent: 58, low: 56, high: 61, examples: [0, 1, 2] }],
  swingSelected: 0,
});

export const shows = "The song after File ▸ Set the Tone… with four examples picked: The tone card, the examples named, tempo ticked with its half and double offered, the key a tie between A minor and C major (unticked), swing ticked, the lens picker, drum habits, loudness and brightness.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS), {
    scripts: [says('{"lenses": ["rnb-gospel", "hip-hop", "pop"], "why": "Swung 16ths near 92 bpm with the snare on 2 and 4 read as an R&B groove."}')],
    opening: { type: "tone", picked: { pick: 1, names: ["Late Bus Home.mp3", "Sundown (demo).m4a", "Porch Light.wav", "Ninety-Two.mp3"] }, examples: [92, 93, 184, 140].map(anExample), reading: TONE_READ },
  });
