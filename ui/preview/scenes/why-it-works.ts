import type { ProjectView } from "../../bridge";
import { clipOverBars, emptyProject, track } from "../../testing/fakeBridge";
import { BAR, played, sceneOf, type Played } from "../sceneParts";

export const shows = "A song in C with a borrowed Fm, a ii–V–I and a syncopated bass: select notes to ask why they work.";

const KEYS = 1;
const BASS = 2;
const BARS = 5;
const IN_C = { root: 0, scale: "major", pitchClasses: [0, 2, 4, 5, 7, 9, 11] };

const chordAt = (bar: number, pitches: readonly number[]): Played[] => pitches.map((pitch) => [pitch, (bar - 1) * 4, 4]);

const CHORDS: Played[] = [
  ...chordAt(1, [48, 52, 55, 60]),
  ...chordAt(2, [48, 53, 56, 60]),
  ...chordAt(3, [50, 53, 57, 60]),
  ...chordAt(4, [43, 53, 59, 62]),
  ...chordAt(5, [48, 52, 55, 59]),
];

const BASS_LINE: Played[] = [
  [36, 0, 0.5],
  [36, 0.5, 1],
  [43, 1.5, 1],
  [46, 2.5, 1.5],
  [41, 4, 4],
  [38, 8, 4],
  [43, 12, 4],
  [36, 16, 4],
];

const project: ProjectView = {
  ...emptyProject,
  tempoBpm: 92,
  lengthBars: BARS,
  lengthTicks: BARS * BAR,
  key: IN_C,
  tracks: [
    track(KEYS, "Keys", { sound: "epiano", clips: [clipOverBars(KEYS, "Chords", 1, BARS, BAR)] }),
    track(BASS, "Bass", { sound: "bass", clips: [clipOverBars(BASS, "Bassline", 1, BARS, BAR)] }),
  ],
  notes: [...played(KEYS, KEYS, CHORDS, 1), ...played(BASS, BASS, BASS_LINE, 100)],
  trackId: KEYS,
};

export const scene = (name: string) => sceneOf(name, project);
