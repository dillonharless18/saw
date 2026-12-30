import type { SectionView } from "../../bridge";
import { kindOf } from "../../testing/fakeSections";
import { BAR, KEYS, PLAYING_MASTER, REAL_SIZED_BUSES, REAL_SIZED_LEVELS, REAL_SIZED_TRACKS, sceneOf, song } from "../sceneParts";

export const SONG_BARS = 72;

const PARTS: readonly (readonly [string, number, number])[] = [
  ["Intro", 1, 4],
  ["Verse 1", 5, 12],
  ["Pre-chorus 1", 13, 14],
  ["Chorus 1", 15, 22],
  ["Verse 2", 23, 30],
  ["Pre-chorus 2", 31, 32],
  ["Chorus 2", 33, 40],
  ["Bridge", 43, 50],
  ["Break", 51, 52],
  ["Chorus 3", 53, 60],
  ["Tag", 61, 62],
  ["Outro", 63, 70],
];

export const SECTIONS: SectionView[] = PARTS.map(([name, first, last], place) => ({
  id: 500 + place,
  name,
  kind: kindOf(name),
  startTick: (first - 1) * BAR,
  endTick: last * BAR,
}));

export const shows = "A song the size of the user's real ones, 25 tracks and 72 bars, with twelve sections, a gap at bars 41 to 42 and the cycle on over Chorus 1, the song map shown.";

export const scene = (name: string) =>
  sceneOf(
    name,
    song(KEYS, {
      tracks: REAL_SIZED_TRACKS,
      buses: REAL_SIZED_BUSES,
      lengthBars: SONG_BARS,
      lengthTicks: SONG_BARS * BAR,
      clipsShown: true,
      sections: SECTIONS,
      cycleOn: true,
      cycleRange: { startTick: SECTIONS[3].startTick, endTick: SECTIONS[3].endTick },
    }),
    { opening: { type: "levels", levels: REAL_SIZED_LEVELS, master: PLAYING_MASTER, buses: [] } },
  );
