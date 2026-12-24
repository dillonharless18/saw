import { KEYS, song, sceneOf } from "../sceneParts";

export const shows = "Settings' Sound pane: the metronome click's Volume, Pitch and Length, and Try.";

export const scene = (name: string) => sceneOf(name, song(KEYS), { opening: { type: "settings", pane: "Sound" } });
