import { HOOK_TRACK, song, sceneOf, HOOK_BREATHIER } from "../sceneParts";

export const shows = "The song with Vox Hook's sound settings window open, its Flute made breathier, with more vibrato and a longer release.";

export const scene = (name: string) =>
  sceneOf(name, song(HOOK_TRACK, { tracks: HOOK_BREATHIER }), { opening: { type: "soundSettings", track: "Vox Hook" } });
