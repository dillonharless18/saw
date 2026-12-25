import type { RepeatView } from "../../bridge";
import { BEAT, newProject, notesOfTrackOne, sceneOf, sungQuietToLoud } from "../sceneParts";

const SUNG = notesOfTrackOne(sungQuietToLoud(2 * BEAT));
const LOUD_REPEATS_UNDER: RepeatView[] = SUNG.map(({ pitch, startTick, durationTicks }) => ({ clipId: 1, trackId: 1, pitch, startTick: startTick - BEAT / 2, durationTicks, velocity: 127 }));

export const shows = "A new project with fourteen sung notes on a white key and a black key, velocity 1 to 127, each lying half over a loud repeat: each word is written in whichever ink reads over the note and the repeat under it.";

export const scene = (name: string) => sceneOf(name, { ...newProject, trackId: 1, notes: SUNG, repeats: LOUD_REPEATS_UNDER });
