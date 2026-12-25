import type { NoteView, RepeatView } from "../../bridge";
import { BEAT, C5, C_SHARP_5, HOOK_WORDS, QUIET_TO_LOUD, newProject, sceneOf } from "../sceneParts";

const sungOn = (pitch: number, firstWord: number): NoteView[] =>
  QUIET_TO_LOUD.map((velocity, place) => ({ clipId: 1, noteId: firstWord + place + 1, trackId: 1, pitch, startTick: place * 2 * BEAT, durationTicks: 2 * BEAT - BEAT / 4, velocity, lyric: HOOK_WORDS[firstWord + place] }));
const SUNG = [...sungOn(C5, 0), ...sungOn(C_SHARP_5, QUIET_TO_LOUD.length)];
const LOUD_REPEATS_UNDER: RepeatView[] = SUNG.map(({ pitch, startTick, durationTicks }) => ({ clipId: 1, trackId: 1, pitch, startTick: startTick - BEAT / 2, durationTicks, velocity: 127 }));

export const shows = "A new project with fourteen sung notes on a white key and a black key, velocity 1 to 127, each lying half over a loud pattern repeat: each word is written in whichever ink reads over the note and the repeat under it.";

export const scene = (name: string) => sceneOf(name, { ...newProject, trackId: 1, notes: SUNG, repeats: LOUD_REPEATS_UNDER });
