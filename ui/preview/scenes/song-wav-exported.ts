import { KEYS, song, sceneOf } from "../sceneParts";

export const shows = "File ▸ Export Song as WAV… finished, with an audio clip's file missing: the notice names the file, the silent clip and Show in Finder.";

const finished = {
  words:
    "Exported “Untitled.wav”: the whole song as you hear it. The audio clip “Take 1” is silent in the song's WAV: its file audio/Vox.wav is missing or cannot be read. Put it back in the project folder and export again.",
  inFinder: "/Music/SAW/Untitled.wav",
};

export const scene = (name: string) => sceneOf(name, song(KEYS), { opening: { type: "exportFinished", item: "exportSongWav", finished } });
