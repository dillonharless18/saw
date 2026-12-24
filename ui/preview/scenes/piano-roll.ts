import { HOOK_TRACK, song, sceneOf } from "../sceneParts";

export const shows = "The same song with Vox Hook showing, the other tracks' notes behind.";

export const scene = (name: string) => sceneOf(name, song(HOOK_TRACK));
