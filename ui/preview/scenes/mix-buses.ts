import { BASS, song, sceneOf, EFFECTS_FOUND, ROUTED_BUSES, ROUTED_TRACKS, PLAYING_BUS_LEVELS, PLAYING_LEVELS, PLAYING_MASTER } from "../sceneParts";

export const shows = "The mixed song in Mix, as if playing, with two buses: Drums and Bass go to Drum Bus (through an effect), Vox Hook to Vocals. Drums is soloed, so Drum Bus's S shows on in the lighter, dashed look.";

export const scene = (name: string) =>
  sceneOf(name, song(BASS, { tracks: ROUTED_TRACKS, buses: ROUTED_BUSES, masterVolume: 85, arrangement: "mix" }), {
    plugins: EFFECTS_FOUND,
    opening: { type: "levels", levels: PLAYING_LEVELS, master: PLAYING_MASTER, buses: PLAYING_BUS_LEVELS },
  });
