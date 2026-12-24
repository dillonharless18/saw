import { HOOK_TRACK, SUNG_QUIET_TO_LOUD, song, sceneOf } from "../sceneParts";

export const shows = "The song with Vox Hook showing, fourteen sung notes on two rows, a white key and a black key, each row going from velocity 1 to 127: each word is written in whichever of two inks reads on its note. Press ⌘A to see them chosen.";

export const scene = (name: string) => sceneOf(name, song(HOOK_TRACK, { notes: SUNG_QUIET_TO_LOUD }));
