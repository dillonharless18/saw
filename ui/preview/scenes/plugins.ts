import { KEYS, song, sceneOf, NO_PLUGINS, PAD_TRACK, SONG_TRACKS } from "../sceneParts";
import type { PluginsView, TrackView } from "../../bridge";

const INSTRUMENT = { id: "au:aumu:dls :appl", name: "DLSMusicDevice", maker: "Apple" };
const INSTRUMENT_NOT_INSTALLED = "au:aumu:Smpl:Acme";
const INSTRUMENTS_FOUND: PluginsView = { ...NO_PLUGINS, found: [INSTRUMENT], notRunning: [{ of: { strip: "track", track: PAD_TRACK }, state: "missing" }] };
const PLAYING_PLUGINS: TrackView[] = SONG_TRACKS.map((shown) =>
  shown.id === KEYS ? { ...shown, plugin: INSTRUMENT.id, pluginSound: "80's Sci-Fi Movie" } : shown.id === PAD_TRACK ? { ...shown, plugin: INSTRUMENT_NOT_INSTALLED } : shown,
);

export const shows = "The song with Keys playing an instrument plugin the scan found, on a named sound, and Pad one that is missing. The \"Sound menus\" switch turns the name buttons into menus.";

export const scene = (name: string) => sceneOf(name, song(KEYS, { tracks: PLAYING_PLUGINS }), { plugins: INSTRUMENTS_FOUND });
