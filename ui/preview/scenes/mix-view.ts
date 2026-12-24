import { BASS, song, sceneOf, EFFECTS_FOUND, MIXED_THROUGH_EFFECTS, PLAYING_LEVELS, PLAYING_MASTER } from "../sceneParts";

export const shows = "The mixed song in Mix (⌘2), as if playing: the song map above a channel strip for each track, Keys through three effects (the second switched off), then Master at the right end.";

export const scene = (name: string) =>
  sceneOf(name, song(BASS, { tracks: MIXED_THROUGH_EFFECTS, masterVolume: 85, arrangement: "mix" }), {
    plugins: EFFECTS_FOUND,
    opening: { type: "levels", levels: PLAYING_LEVELS, master: PLAYING_MASTER },
  });
