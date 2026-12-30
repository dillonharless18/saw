import { BASS, SONG_TRACKS, song, sceneOf } from "../sceneParts";

export const shows = "Keep AI Out on the Bass: the crossed-out robot after its M and S, and the piano roll saying the user's own edits still work; the other heads show it only when pointed at or focused.";

export const scene = (name: string) => sceneOf(name, song(BASS, { tracks: SONG_TRACKS.map((shown) => (shown.id === BASS ? { ...shown, locked: true } : shown)) }));
