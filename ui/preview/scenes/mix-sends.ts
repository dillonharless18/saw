import { BASS, song, sceneOf, EFFECTS_FOUND, SEND_BUSES, SENDING_TRACKS, PLAYING_LEVELS, PLAYING_MASTER } from "../sceneParts";

export const shows = "The mixed song in Mix with three buses, Echo, Room and Plate: Keys sends to two, Vox Hook to all three (its Add send greyed out), Pad to one, each send's amount on its own slider above Add send.";

export const scene = (name: string) =>
  sceneOf(name, song(BASS, { tracks: SENDING_TRACKS, buses: SEND_BUSES, masterVolume: 85, arrangement: "mix" }), {
    plugins: EFFECTS_FOUND,
    opening: { type: "levels", levels: PLAYING_LEVELS, master: PLAYING_MASTER },
  });
