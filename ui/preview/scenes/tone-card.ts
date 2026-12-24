import { says } from "../../testing/scriptedProvider";
import { anExample } from "../../testing/toneFixture";
import { KEYS, song, sceneOf, TONE_READ } from "../sceneParts";

export const shows = "The song after File ▸ Set the Tone… with four examples picked: The tone card, the examples named, tempo ticked with its half and double offered, the key a tie between A minor and C major (unticked), swing ticked, the lens picker, drum habits, loudness and brightness.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS), {
    scripts: [says('{"lenses": ["rnb-gospel", "hip-hop", "pop"], "why": "Swung 16ths near 92 bpm with the snare on 2 and 4 read as an R&B groove."}')],
    opening: { type: "tone", picked: { pick: 1, names: ["Late Bus Home.mp3", "Sundown (demo).m4a", "Porch Light.wav", "Ninety-Two.mp3"] }, examples: [92, 93, 184, 140].map(anExample), reading: TONE_READ },
  });
