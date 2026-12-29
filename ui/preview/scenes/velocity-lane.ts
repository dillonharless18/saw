import { HOOK_TRACK, song, sceneOf, SONG_NOTES } from "../sceneParts";

const PHRASED = [70, 88, 96, 112, 84, 64, 100, 72, 90, 98, 120, 92, 60, 104];

const HOOK_PHRASED = SONG_NOTES.map((note) => (note.trackId === HOOK_TRACK ? { ...note, velocity: PHRASED[note.noteId - 300] } : note));

export const shows = "The song with Vox Hook showing, its fourteen notes played at velocities from 60 to 120: with Velocity on among the lane switches, the velocity lane under the roll has a bar for each, as tall as its velocity and as strong as its note. Drag a bar to set it, or across several to set them in one stroke.";

export const scene = (name: string) => sceneOf(name, song(HOOK_TRACK, { notes: HOOK_PHRASED }));
