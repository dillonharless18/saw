import { TWENTY_THREE_PADS } from "../../testing/kits";
import { DRUMS, BEAT_WITH_CRASHES, song, sceneOf } from "../sceneParts";

export const shows = "The same song on a kit of twenty-three pads, the switch off: the rows scroll, opening at the foot where the kick is.";

export const scene = (name: string) => sceneOf(name, song(DRUMS, { pads: TWENTY_THREE_PADS, notes: BEAT_WITH_CRASHES }));
