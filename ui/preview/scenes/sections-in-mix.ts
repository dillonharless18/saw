import { BAR, KEYS, PLAYING_MASTER, REAL_SIZED_BUSES, REAL_SIZED_LEVELS, REAL_SIZED_TRACKS, sceneOf, song } from "../sceneParts";
import { SECTIONS, SONG_BARS } from "./sections";

export const shows = "The sections scene in Mix (⌘2): the twelve sections in their strip on top of the song map, above the channel strips.";

export const scene = (name: string) =>
  sceneOf(
    name,
    song(KEYS, {
      tracks: REAL_SIZED_TRACKS,
      buses: REAL_SIZED_BUSES,
      lengthBars: SONG_BARS,
      lengthTicks: SONG_BARS * BAR,
      sections: SECTIONS,
      arrangement: "mix",
    }),
    { opening: { type: "levels", levels: REAL_SIZED_LEVELS, master: PLAYING_MASTER, buses: [] } },
  );
