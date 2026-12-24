import { KEYS, song, sceneOf, DRUMS_BASS_AND_PAD_FOLDED } from "../sceneParts";

export const shows = "The mixed song with Drums, Bass and Pad folded to their name, M, S and Vol; Keys showing and Vox Hook open.";

export const scene = (name: string) => sceneOf(name, song(KEYS, { tracks: DRUMS_BASS_AND_PAD_FOLDED }));
