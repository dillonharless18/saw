import { BASS, song, sceneOf, EFFECTS_FOUND, SAWS_REVERB_FOUND, SENDING_TRACKS, ROOM_BUS, SEND_BUSES } from "../sceneParts";
import type { BusView } from "../../bridge";

const ROOM_THROUGH_SAWS_REVERB: BusView[] = SEND_BUSES.map((shown) => (shown.id === ROOM_BUS ? { ...shown, effects: [SAWS_REVERB_FOUND.id], effectsOn: [true] } : shown));

export const shows = "The mixed song in Mix with SAW's Reverb on the Room bus, its small window opened from the slot: a Size knob and a Mix knob. Turn either to see its value follow.";

export const scene = (name: string) =>
  sceneOf(name, song(BASS, { tracks: SENDING_TRACKS, buses: ROOM_THROUGH_SAWS_REVERB, masterVolume: 85, arrangement: "mix" }), {
    plugins: { ...EFFECTS_FOUND, effects: [SAWS_REVERB_FOUND, ...EFFECTS_FOUND.effects] },
    opening: { type: "drawnEffect", strip: "Room", effect: "Reverb" },
  });
