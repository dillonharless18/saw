import { KEYS, song, sceneOf, EFFECTS_FOUND, SONG_TRACKS, LOWPASS, DELAY, NOT_INSTALLED } from "../sceneParts";
import type { TrackView } from "../../bridge";

const KEYS_THROUGH_EFFECTS: TrackView[] = SONG_TRACKS.map((shown) => (shown.id === KEYS ? { ...shown, effects: [LOWPASS.id, DELAY.id, NOT_INSTALLED], effectsOn: [true, false, true] } : shown));

export const shows = "The song with Keys showing, through three effects: two the scan found, the second switched off, and one missing.";

export const scene = (name: string) => sceneOf(name, song(KEYS, { tracks: KEYS_THROUGH_EFFECTS }), { plugins: EFFECTS_FOUND });
