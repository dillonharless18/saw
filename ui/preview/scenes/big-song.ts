import { KEYS, song, sceneOf, ARRANGED_TRACKS, ARRANGED_NOTES } from "../sceneParts";
import type { NoteView, TrackView } from "../../bridge";

const BIG_SONG_COPIES = 20;
const copyId = (id: number, take: number) => id + 1000 * take;
const BIG_SONG_TRACKS: TrackView[] = Array.from({ length: BIG_SONG_COPIES }, (_, take) =>
  ARRANGED_TRACKS.map((each) =>
    take === 0 ? each : { ...each, id: copyId(each.id, take), name: `${each.name} ${take + 1}`, clips: each.clips.map((clip) => ({ ...clip, id: copyId(clip.id, take) })) },
  ),
).flat();
const BIG_SONG_NOTES: NoteView[] = Array.from({ length: BIG_SONG_COPIES }, (_, take) =>
  ARRANGED_NOTES.map((note) => (take === 0 ? note : { ...note, trackId: copyId(note.trackId, take), clipId: copyId(note.clipId, take), noteId: copyId(note.noteId, take) })),
).flat();

export const shows = "The song map scene's five tracks twenty times over, a hundred tracks with their notes, for timing clicks on a large project.";

export const scene = (name: string) => sceneOf(name, song(KEYS, { tracks: BIG_SONG_TRACKS, notes: BIG_SONG_NOTES, clipsShown: true }));
