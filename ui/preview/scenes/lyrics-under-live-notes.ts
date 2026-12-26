import type { LiveNoteView } from "../../bridge";
import { BEAT, newProject, notesOfTrackOne, sceneOf, sungQuietToLoud } from "../sceneParts";

const SUNG = notesOfTrackOne(sungQuietToLoud(2 * BEAT));
const PLAYED_IN_OVER_THEM: LiveNoteView[] = SUNG.map(({ pitch, startTick, durationTicks }, place) => ({
  pitch,
  startTick: startTick + BEAT / 2,
  durationTicks,
  velocity: [127, 64, 1][place % 3],
}));

export const shows =
  "A new project with fourteen sung notes on a white key and a black key, velocity 1 to 127, while notes are being recorded over them: each live note, of velocity 127, 64 or 1, starts half a beat into a sung note and covers the rest of its word.";

export const scene = (name: string) =>
  sceneOf(name, { ...newProject, trackId: 1, notes: SUNG }, { opening: { type: "liveNotes", live: { trackId: 1, notes: PLAYED_IN_OVER_THEM } } });
