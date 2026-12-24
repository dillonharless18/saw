import { BAR, SONG_BARS, KEYS, song, sceneOf, ARRANGED_THREE_TIMES, ARRANGED_NOTES } from "../sceneParts";

export const shows = "The song map scene with its five tracks three times over, fifteen rows, and the map dragged taller, to 240 px, so every row shows. Drag its bottom edge, double-click it, or focus it and press Up/Down, to resize it.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS, { tracks: ARRANGED_THREE_TIMES, notes: ARRANGED_NOTES, clipsShown: true, songMapHeight: 240, cycleOn: true, cycleRange: { startTick: 4 * BAR, endTick: SONG_BARS * BAR } }));
