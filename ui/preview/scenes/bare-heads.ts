import { KEYS, song, MIXED_TRACKS, sceneOf } from "../sceneParts";

export const shows = "The mixed song with View ▸ Track Heads' Pan and Notes Behind Switches both off: each open head is its name, M, S, its sound line, and Vol; Duplicate, Delete and the two notes-behind switches are in its right-click menu.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS, { tracks: MIXED_TRACKS, masterVolume: 85 }), {
    opening: { type: "trackHeads", hidden: ["pan", "notesBehind"] },
  });
