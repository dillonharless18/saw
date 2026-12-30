import { BASS, SONG_TRACKS, song, sceneOf } from "../sceneParts";

export const shows = "The Bass's menu, right-clicked, with Keep AI Out ticked after the notes switches, its crossed-out robot beside it.";

export const scene = (name: string) =>
  sceneOf(name, song(BASS, { tracks: SONG_TRACKS.map((shown) => (shown.id === BASS ? { ...shown, locked: true } : shown)) }), { opening: { type: "trackMenu", track: "Bass" } });
