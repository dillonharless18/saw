import { HOOK_TRACK, song, sceneOf, type Played, played, SONG_NOTES, HOOK_WORDS, C5, C_SHARP_5, QUIET_TO_LOUD } from "../sceneParts";
import type { NoteView } from "../../bridge";

const FIRST_HOOK_BEAT = 16;
const quietToLoudOn = (pitch: number, firstBeat: number): Played[] => QUIET_TO_LOUD.map((velocity, place) => [pitch, firstBeat + place, 1, velocity]);
const SUNG_QUIET_TO_LOUD: NoteView[] = [
  ...SONG_NOTES.filter((note) => note.trackId !== HOOK_TRACK),
  ...played(HOOK_TRACK, HOOK_TRACK, [...quietToLoudOn(C5, FIRST_HOOK_BEAT), ...quietToLoudOn(C_SHARP_5, FIRST_HOOK_BEAT + QUIET_TO_LOUD.length)], 300).map((note, place) => ({ ...note, lyric: HOOK_WORDS[place] })),
];

export const shows = "The song with Vox Hook showing, fourteen sung notes on two rows, a white key and a black key, each row going from velocity 1 to 127: each word is written in whichever of two inks reads on its note. Press ⌘A to see them chosen.";

export const scene = (name: string) => sceneOf(name, song(HOOK_TRACK, { notes: SUNG_QUIET_TO_LOUD }));
