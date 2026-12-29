import { KEYS, song, sceneOf, SONG_NOTES } from "../sceneParts";

const VOICED = [96, 72, 84];

const KEYS_VOICED = SONG_NOTES.map((note) => (note.trackId === KEYS ? { ...note, velocity: VOICED[(note.noteId - 200) % VOICED.length] } : note));

export const shows = "The song with Keys showing, four three-note chords whose notes are played at velocities 96, 72 and 84: with Velocity on among the lane switches, in the velocity lane a chord's notes share one place, each with its own cap. Click one note of a chord and drag its bar to move only that note; with none of the chord chosen a drag moves all three.";

export const scene = (name: string) => sceneOf(name, song(KEYS, { notes: KEYS_VOICED }));
