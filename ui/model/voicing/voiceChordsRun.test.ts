import { describe, expect, it } from "vitest";
import { pitchesOf } from "../../testing/chordsForTests";
import type { NoteView, ProjectView } from "../../bridge";
import { emptyProject, track } from "../../testing/fakeBridge";
import { WHOLE_TRACK } from "../barRange";
import { substitutionsTold, voiceChordsAsked, voicedWrite, type VoiceChordsAsked } from "./voiceChordsRun";

const BEAT = emptyProject.ticksPerBeat;
const BAR = emptyProject.ticksPerBar;

let nextId = 1;
const note = (pitch: number, startTick: number, durationTicks = BAR, lyric = ""): NoteView => ({ clipId: 1, noteId: nextId++, trackId: 1, pitch, startTick, durationTicks, velocity: 90, lyric });
const struck = (names: string, startTick: number, durationTicks = BAR) => pitchesOf(names).map((pitch) => note(pitch, startTick, durationTicks));

const SONG_BARS = 8;
const withNotes = (notes: readonly NoteView[]): ProjectView => ({ ...emptyProject, lengthBars: SONG_BARS, lengthTicks: SONG_BARS * BAR, tracks: [track(1, "Keys"), track(2, "Bass")], trackId: 1, notes: [...notes] });

const asked = (more: Partial<VoiceChordsAsked> = {}): VoiceChordsAsked => ({
  track: "Keys",
  startBar: 1,
  endBar: 3,
  chords: "",
  instrument: "any",
  style: "smooth",
  lowest: "",
  highest: "",
  summary: "Smoother chords.",
  ...more,
});

const written = (project: ProjectView, request: VoiceChordsAsked) => {
  const result = voicedWrite(project, request);
  if ("refusal" in result) throw new Error(result.refusal);
  return result.request;
};

const lines = (notes: string) => notes.split("\n").sort();

describe("voicing the chords on a track", () => {
  const twoFiveOne = [...struck("D4 F4 A4 C5", 0), ...struck("G3 B3 D4 F4", BAR), ...struck("C3 E3 G3 B3", 2 * BAR)];

  it("re-voices each chord from the one before, keeping the first as played, and says each chord's notes and group", () => {
    const { write, told } = written(withNotes(twoFiveOne), asked());
    expect(write).toMatchObject({ track: "Keys", startBar: 1, endBar: 3, summary: "Smoother chords.", variation: null });
    expect(lines(write.notes)).toEqual(
      lines(["1.1.000 D4 1/1 v90", "1.1.000 F4 1/1 v90", "1.1.000 A4 1/1 v90", "1.1.000 C5 1/1 v90", "2.1.000 D4 1/1 v90", "2.1.000 F4 1/1 v90", "2.1.000 G4 1/1 v90", "2.1.000 B4 1/1 v90", "3.1.000 C4 1/1 v90", "3.1.000 E4 1/1 v90", "3.1.000 G4 1/1 v90", "3.1.000 B4 1/1 v90"].join("\n")),
    );
    expect(told).toContain("Voiced 3 of 3 chords on Keys, bars 1 to 3 (any, smooth); the largest move of any voice between chords is 2 semitones.");
    expect(told).toContain("1.1.000 Dm7: D4 F4 A4 C5 (V-1)");
    expect(told).toContain("2.1.000 G7: D4 F4 G4 B4 (V-1)");
  });

  it("keeps the notes that aren't chords, lyrics and all", () => {
    const melody = note(76, BEAT, BEAT, 'say "hi"');
    const { write } = written(withNotes([...twoFiveOne, melody]), asked());
    expect(write.notes).toContain('1.2.000 E5 1/4 v90 "say \\"hi\\""');
  });

  it("gives guitar voicings with their frets, within the guitar's reach", () => {
    const { told } = written(withNotes(twoFiveOne), asked({ instrument: "guitar" }));
    expect(told).toMatch(/1\.1\.000 Dm7: .* \(V-\d+, frets [x\d-]+\)/);
  });

  it("keeps to a voicing group when one is asked for", () => {
    const { told } = written(withNotes(twoFiveOne), asked({ style: "V-2" }));
    expect(told.match(/\(V-\d+\)/g)).toEqual(["(V-2)", "(V-2)", "(V-2)"]);
  });

  it("replaces only the chords under the listed ones", () => {
    const { write } = written(withNotes(twoFiveOne), asked({ chords: "1.1 Am 4" }));
    expect(write.notes).toContain("2.1.000 G3 1/1 v90");
    const barOne = write.notes.split("\n").filter((line) => line.startsWith("1.1.000"));
    expect(barOne.map((line) => line.split(" ")[1].replace(/\d/g, "")).sort()).toEqual(["A", "A", "C", "E"]);
  });

  it("says when no voicing in the style asked fits a chord", () => {
    const { told } = written(withNotes(struck("C4 E4 G4 C5", 0)), asked({ startBar: 1, endBar: 1, style: "V-2" }));
    expect(told).toContain("none in the style asked fits here");
  });

  it("voices a chord list onto the track, replacing the chords there", () => {
    const { write, told } = written(withNotes(twoFiveOne), asked({ chords: "1.1 Cmaj7 4\n2.1 Am7 4; 3.1 Dm7 2\n3.3 G7 2" }));
    expect(told).toContain("Voiced 4 of 4 chords");
    expect(write.notes.split("\n")).toHaveLength(16);
    expect(write.notes).toContain("3.3.000");
    expect(write.notes).not.toContain("3.1.000 E3");
  });

  it("splits an inner voice holding the root of a held triad into a moving line, the others held", () => {
    const { write, told } = written(withNotes(struck("A3 C4 E4 A4", 0)), asked({ startBar: 1, endBar: 1, style: "moving_line" }));
    const notes = write.notes.split("\n");
    expect(notes.filter((line) => line.includes(" 1/1 "))).toHaveLength(3);
    expect(notes.filter((line) => line.includes(" 1/4 ")).map((line) => line.split(" ")[1])).toEqual(["A4", "G#4", "G4", "F#4"]);
    expect(told).toContain("moving line");
  });

  it("keeps a melody note struck with a chord: one sung to a lyric, or a top note held for its own length", () => {
    const sung = note(74, BAR, BEAT, "sing");
    const top = note(76, 2 * BAR, 2 * BEAT);
    const { write, told } = written(withNotes([...twoFiveOne, sung, top]), asked());
    expect(write.notes).toContain('2.1.000 D5 1/4 v90 "sing"');
    expect(write.notes).toContain("3.1.000 E5 1/2 v90");
    expect(told).toContain("2.1.000 G7:");
    expect(told).toContain("3.1.000 Cmaj7:");
  });

  it("leaves notes SAW can't name as they are, and says so", () => {
    const { write, told } = written(withNotes(struck("C4 C#4 D4", 0)), asked({ startBar: 1, endBar: 1 }));
    expect(told).toContain("left as it is (SAW can't name these notes as a chord)");
    expect(write.notes.split("\n")).toHaveLength(3);
  });

  it("refuses bars with no chords, a bad chord line and a narrow range", () => {
    expect(voicedWrite(withNotes([note(60, 0)]), asked())).toHaveProperty("refusal");
    expect(voicedWrite(withNotes([]), asked({ chords: "1.1 Hmaj7 4" }))).toHaveProperty("refusal");
    expect(voicedWrite(withNotes([]), asked({ chords: "4.1 C 4" }))).toHaveProperty("refusal");
    expect(voicedWrite(withNotes(twoFiveOne), asked({ lowest: "C4", highest: "A4" }))).toHaveProperty("refusal");
    expect(voicedWrite(withNotes(twoFiveOne), asked({ track: "Drums" }))).toHaveProperty("refusal");
  });
});

describe("what voice_chords is asked", () => {
  const input = { track: "Keys", start_bar: WHOLE_TRACK, end_bar: WHOLE_TRACK, chords: "", instrument: "keyboard", style: "open", lowest: "", highest: "", summary: "Open voicings." };

  it("takes every field and checks each", () => {
    expect(voiceChordsAsked(input)).toEqual({ request: { track: "Keys", startBar: 0, endBar: 0, chords: "", instrument: "keyboard", style: "open", lowest: "", highest: "", summary: "Open voicings." } });
    expect(voiceChordsAsked({ ...input, instrument: "banjo" })).toHaveProperty("refusal");
    expect(voiceChordsAsked({ ...input, style: "V-15" })).toHaveProperty("refusal");
    expect(voiceChordsAsked({ ...input, start_bar: 0, end_bar: 2 })).toHaveProperty("refusal");
    expect(voiceChordsAsked({ ...input, summary: "" })).toHaveProperty("refusal");
  });
});

describe("suggesting substitutions", () => {
  it("lists each chord once, where it is, with what could stand in and why", () => {
    const project = withNotes([...struck("G3 B3 D4 F4", 0), ...struck("G3 B3 D4 F4", BAR), ...struck("C4 C#4 D4", 2 * BAR)]);
    const told = substitutionsTold(project, { track: "Keys", startBar: WHOLE_TRACK, endBar: WHOLE_TRACK });
    expect(told).toHaveProperty("request");
    const text = "request" in told ? told.request : "";
    expect(text).toContain("G7 at 1.1.000, 2.1.000: ");
    expect(text).toContain("G9, G13, G7sus4 (same dominant family"); expect(text).toContain("Db7 (a dominant a flat fifth away shares its 3rd and 7th: the tritone substitute)");
    expect(text).toContain("C4 C#4 D4 at 3.1.000: SAW can't name these notes as a chord");
  });
});
