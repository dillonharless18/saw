import { HOOK_TRACK, SUNG_HOOK, song, sceneOf } from "../sceneParts";

export const shows = "The same with no word marked: Your stress marks says how a word gets there.";

export const scene = (name: string) => sceneOf(name, song(HOOK_TRACK, { notes: SUNG_HOOK }), { opening: { type: "lyricsList", asked: null } });
