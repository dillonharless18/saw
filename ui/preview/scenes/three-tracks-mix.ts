import { BASS, song, sceneOf, THREE_TRACKS, THREE_TRACKS_NOTES } from "../sceneParts";

export const shows = "Three tracks and no buses in Mix, so the strips have room to spare.";

export const scene = (name: string) => sceneOf(name, song(BASS, { tracks: THREE_TRACKS, notes: THREE_TRACKS_NOTES, masterVolume: 85, arrangement: "mix" }));
