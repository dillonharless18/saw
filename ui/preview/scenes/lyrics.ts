import { HOOK_TRACK, SUNG_HOOK, song, sceneOf } from "../sceneParts";

export const shows = "The song with Vox Hook showing, a word sung on each of its notes. Double-click a note, or choose one and press L, to type its lyric; Tab moves to the next note.";

export const scene = (name: string) => sceneOf(name, song(HOOK_TRACK, { notes: SUNG_HOOK }));
