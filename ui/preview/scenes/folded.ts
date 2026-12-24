import { KEYS, song, sceneOf, DRUMS, BASS, PAD_TRACK, MIXED_TRACKS } from "../sceneParts";
import type { TrackView } from "../../bridge";

const DRUMS_BASS_AND_PAD_FOLDED: TrackView[] = MIXED_TRACKS.map((shown) => ({ ...shown, folded: [DRUMS, BASS, PAD_TRACK].includes(shown.id) }));

export const shows = "The mixed song with Drums, Bass and Pad folded to their name, M, S and Vol; Keys showing and Vox Hook open.";

export const scene = (name: string) => sceneOf(name, song(KEYS, { tracks: DRUMS_BASS_AND_PAD_FOLDED }));
