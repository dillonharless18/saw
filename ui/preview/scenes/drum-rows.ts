import { THIRTEEN_PADS } from "../../testing/kits";
import { DRUMS, BEAT_WITH_CRASHES, song, sceneOf } from "../sceneParts";

export const shows = "The song with Drums showing on a kit of thirteen pads, a crash every four bars: every pad's row, Show Only Sounds in Use off (the icon switch above the pad names). In a short window the rows scroll up and down.";

export const scene = (name: string) => sceneOf(name, song(DRUMS, { pads: THIRTEEN_PADS, notes: BEAT_WITH_CRASHES }));
