import { KEYS, song, sceneOf, INSTRUMENTS_FOUND, PLAYING_PLUGINS } from "../sceneParts";

export const shows = "The song with Keys playing an instrument plugin the scan found, on a named sound, and Pad one that is missing. The \"Sound menus\" switch turns the name buttons into menus.";

export const scene = (name: string) => sceneOf(name, song(KEYS, { tracks: PLAYING_PLUGINS }), { plugins: INSTRUMENTS_FOUND });
