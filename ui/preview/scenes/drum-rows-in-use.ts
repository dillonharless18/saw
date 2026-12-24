import { THIRTEEN_PADS } from "../../testing/kits";
import { DRUMS, BEAT_WITH_CRASHES, song, sceneOf } from "../sceneParts";

export const shows = "The same with Show Only Sounds in Use on: only the kick, snare, closed hat and crash rows. Delete a row's last hit and the row stays until the switch is flipped again.";

export const scene = (name: string) => sceneOf(name, song(DRUMS, { pads: THIRTEEN_PADS, notes: BEAT_WITH_CRASHES }), { opening: { type: "soundsInUse" } });
