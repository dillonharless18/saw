import { HOOK_TRACK, song, sceneOf, SONG_TRACKS } from "../sceneParts";
import type { TrackView } from "../../bridge";

const HOOK_BREATHIER: TrackView[] = SONG_TRACKS.map((shown) =>
  shown.id === HOOK_TRACK && shown.soundSettings !== null
    ? { ...shown, soundSettings: { ...shown.soundSettings, breath: 0.15, vibratoDepth: 0.008, releaseS: 0.3 } }
    : shown,
);

export const shows = "The song with Vox Hook's sound settings window open, its Flute made breathier, with more vibrato and a longer release.";

export const scene = (name: string) =>
  sceneOf(name, song(HOOK_TRACK, { tracks: HOOK_BREATHIER }), { opening: { type: "soundSettings", track: "Vox Hook" } });
