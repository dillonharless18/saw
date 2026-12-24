import { HOOK_TRACK, SUNG_HOOK, WORDS_MARKED, song, sceneOf } from "../sceneParts";

export const shows = "The `lyrics` scene with Lyrics open in the chat: Your stress marks lists four words, \"either\" said a way chosen (EYE-ther), \"fire\" with typed syllables and no mark, \"the\" marked strong, and \"tonight\" with both. \"either\" and \"the\" each have a Said menu of the ways CMUdict knows.";

export const scene = (name: string) => sceneOf(name, song(HOOK_TRACK, { notes: SUNG_HOOK, ...WORDS_MARKED }), { opening: { type: "lyricsList" } });
