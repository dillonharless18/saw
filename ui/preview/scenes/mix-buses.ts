import { BASS, song, sceneOf, EFFECTS_FOUND, PLAYING_LEVELS, PLAYING_MASTER, DRUMS, HOOK_TRACK, LOWPASS, MIXED_THROUGH_EFFECTS } from "../sceneParts";
import type { BusView, TrackView } from "../../bridge";
import { bus } from "../../testing/fakeBridge";

const DRUM_BUS = 4;
const VOCAL_BUS = 5;
const ROUTED_BUSES: BusView[] = [
  bus(DRUM_BUS, "Drum Bus", { effects: [LOWPASS.id], effectsOn: [true], keptHeardBy: ["Drums"], busesItMaySendTo: [VOCAL_BUS] }),
  bus(VOCAL_BUS, "Vocals", { volume: 0.8, pan: -10, busesItMaySendTo: [DRUM_BUS] }),
];
const ROUTED_TRACKS: TrackView[] = MIXED_THROUGH_EFFECTS.map((mixed) => {
  const outputBus = mixed.id === DRUMS || mixed.id === BASS ? DRUM_BUS : mixed.id === HOOK_TRACK ? VOCAL_BUS : null;
  return { ...mixed, outputBus, soloed: mixed.id === DRUMS, busesItMaySendTo: [DRUM_BUS, VOCAL_BUS] };
});
const PLAYING_BUS_LEVELS = [
  { bus: DRUM_BUS, level: 0.6, clipped: false },
  { bus: VOCAL_BUS, level: 0.3, clipped: false },
];

export const shows = "The mixed song in Mix, as if playing, with two buses: Drums and Bass go to Drum Bus (through an effect), Vox Hook to Vocals. Drums is soloed, so Drum Bus's S shows on in the lighter, dashed look.";

export const scene = (name: string) =>
  sceneOf(name, song(BASS, { tracks: ROUTED_TRACKS, buses: ROUTED_BUSES, masterVolume: 85, arrangement: "mix" }), {
    plugins: EFFECTS_FOUND,
    opening: { type: "levels", levels: PLAYING_LEVELS, master: PLAYING_MASTER, buses: PLAYING_BUS_LEVELS },
  });
