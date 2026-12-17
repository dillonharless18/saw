import { describe, expect, it } from "vitest";
import type { NoteView } from "../../bridge";
import { voicesOf, type TrackNotes } from "./voices";

const BEAT = 480;
let nextId = 1;
const note = (pitch: number, beat: number, beats = 1, trackId = 1): NoteView => ({
  clipId: 1,
  noteId: nextId++,
  trackId,
  pitch,
  startTick: beat * BEAT,
  durationTicks: beats * BEAT,
  velocity: 100,
  lyric: "",
});
const track = (name: string, notes: NoteView[], id = 1): TrackNotes => ({ id, name, notes });
const pitchesOf = (voices: ReturnType<typeof voicesOf>) => Object.fromEntries(voices.map((voice) => [voice.name, voice.notes.map((each) => each.note.pitch)]));

describe("tracks' notes as voices", () => {
  it("keep a melody as one voice named by its track, even when its notes overlap a little", () => {
    const melody = [note(60, 0, 1.1), note(62, 1, 1.1), note(64, 2)];
    expect(pitchesOf(voicesOf([track("Flute", melody)]))).toEqual({ Flute: [60, 62, 64] });
  });

  it("split a track's chords into voices from the top, each chord tone keeping its voice", () => {
    const chords = [note(48, 0), note(55, 0), note(64, 0), note(72, 0), note(53, 1), note(57, 1), note(65, 1), note(72, 1)];
    expect(pitchesOf(voicesOf([track("Choir", chords)]))).toEqual({
      "Choir (soprano)": [72, 72],
      "Choir (alto)": [64, 65],
      "Choir (tenor)": [55, 57],
      "Choir (bass)": [48, 53],
    });
  });

  it("let a moving top line take the top voice while the chord under it holds", () => {
    const notes = [note(48, 0, 4), note(55, 0, 4), note(64, 0), note(65, 1), note(67, 2)];
    expect(pitchesOf(voicesOf([track("Keys", notes)]))).toEqual({ "Keys (top)": [64, 65, 67], "Keys (middle)": [55], "Keys (bottom)": [48] });
  });

  it("order the voices of several tracks top to bottom by their average pitch", () => {
    const voices = voicesOf([track("Bass", [note(40, 0, 1, 2), note(43, 1, 1, 2)], 2), track("Lead", [note(72, 0), note(74, 1)])]);
    expect(voices.map((voice) => voice.name)).toEqual(["Lead", "Bass"]);
  });

  it("name parts upper and lower for two, and by place from the top past four", () => {
    expect(voicesOf([track("Pad", [note(60, 0), note(67, 0)])]).map((voice) => voice.name)).toEqual(["Pad (upper)", "Pad (lower)"]);
    const five = [60, 64, 67, 70, 74].map((pitch) => note(pitch, 0));
    expect(voicesOf([track("Pad", five)]).map((voice) => voice.name)).toEqual([1, 2, 3, 4, 5].map((at) => `Pad (voice ${at} from the top)`));
  });

  it("cut held notes when a new chord needs every voice", () => {
    const [low, high] = [note(48, 0, 4), note(60, 0, 4)];
    const voices = voicesOf([track("Keys", [low, high, note(50, 1), note(62, 1)])]);
    expect(voices.map((voice) => voice.notes.map((each) => each.endTick))).toEqual([
      [BEAT, 2 * BEAT],
      [BEAT, 2 * BEAT],
    ]);
  });
});
