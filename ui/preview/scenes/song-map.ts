import { BAR, SONG_BARS, KEYS, song, sceneOf, ARRANGED_TRACKS, ARRANGED_NOTES } from "../sceneParts";

export const shows = "The song with Keys showing and the song map above the piano roll: a row per track, the Keys row lit, the cycle on over bars 5 to 8.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS, { tracks: ARRANGED_TRACKS, notes: ARRANGED_NOTES, clipsShown: true, cycleOn: true, cycleRange: { startTick: 4 * BAR, endTick: SONG_BARS * BAR } }));
