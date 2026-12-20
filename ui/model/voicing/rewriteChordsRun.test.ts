import { describe, expect, it } from "vitest";
import type { NoteView, ProjectView } from "../../bridge";
import { pitchesOf } from "../../testing/chordsForTests";
import { emptyProject, track } from "../../testing/fakeBridge";
import { rewriteAsked, rewrittenWrite, type RewriteAsked } from "./rewriteChordsRun";

const BEAT = emptyProject.ticksPerBeat;
const BAR = emptyProject.ticksPerBar;
const SONG_BARS = 8;

let nextId = 1;
const note = (pitch: number, startTick: number, durationTicks = BAR, lyric = ""): NoteView => ({ clipId: 1, noteId: nextId++, trackId: 1, pitch, startTick, durationTicks, velocity: 90, lyric });
const struck = (names: string, startTick: number, durationTicks = BAR) => pitchesOf(names).map((pitch) => note(pitch, startTick, durationTicks));
const withNotes = (notes: readonly NoteView[], key: ProjectView["key"] = null): ProjectView => ({
  ...emptyProject,
  lengthBars: SONG_BARS,
  lengthTicks: SONG_BARS * BAR,
  tracks: [track(1, "Keys")],
  trackId: 1,
  notes: [...notes],
  key,
});

const asked = (more: Partial<RewriteAsked> = {}): RewriteAsked => ({ track: "Keys", startBar: 1, endBar: 4, method: "tritone_sub", key: "C", ...more });

const rewritten = (project: ProjectView, request: RewriteAsked) => {
  const result = rewrittenWrite(project, request);
  if ("refusal" in result) throw new Error(result.refusal);
  return result.request;
};

const twoFiveOne = [...struck("D4 F4 A4 C5", 0), ...struck("G3 B3 D4 F4", BAR), ...struck("C4 E4 G4 B4", 2 * BAR), ...struck("C4 E4 G4 B4", 3 * BAR)];
const pitchesAt = (notes: string, position: string) =>
  notes
    .split("\n")
    .filter((line) => line.startsWith(`${position} `))
    .map((line) => line.split(" ")[1]);

describe("rewriting the chords on a track", () => {
  it("swaps the G7 for a Db7 voice-led from the Dm7, keeps the other chords' notes, and names the method on the card", () => {
    const { write, told } = rewritten(withNotes(twoFiveOne), asked());

    expect(write?.summary).toBe("Tritone substitution: G7 → Db7 at 2.1.000");
    expect(pitchesAt(write!.notes, "1.1.000")).toEqual(["D4", "F4", "A4", "C5"]);
    expect(pitchesAt(write!.notes, "2.1.000").sort()).toEqual(["C#4", "F4", "G#4", "B4"].sort());
    expect(pitchesAt(write!.notes, "3.1.000")).toEqual(["C4", "E4", "G4", "B4"]);
    expect(told).toContain("1.1.000 Dm7: left alone (not a dominant seventh, so it has no tritone substitute)");
  });

  it("opens no proposal when no chord changes, and says why", () => {
    const { write, told } = rewritten(withNotes(struck("D4 F4 A4 C5", 0)), asked());

    expect(write).toBeNull();
    expect(told).toContain("Nothing to rewrite");
  });

  it("mirrors the chords round the key's axis, taking the key from the project when none is named", () => {
    const project = withNotes(twoFiveOne, { root: 0, scale: "major", pitchClasses: [0, 2, 4, 5, 7, 9, 11] });
    const { write } = rewritten(project, asked({ method: "negative_harmony", key: "" }));

    expect(write?.summary).toBe("Negative harmony: Dm7 → Bb6 at 1.1.000; G7 → Fm6 at 2.1.000; Cmaj7 → Abmaj7 at 3.1.000; Cmaj7 → Abmaj7 at 4.1.000");
  });

  it("runs the ii–V into Coltrane's cycle of major thirds before the last major chord", () => {
    const { write } = rewritten(withNotes(twoFiveOne), asked({ method: "coltrane_changes" }));

    expect(write?.summary).toBe("Coltrane changes: Dm7 G7 Cmaj7 → Dm7 Eb7 Abmaj7 B7 Emaj7 G7 at 1.1.000, arriving at Cmaj7 at 4.1.000");
    expect(pitchesAt(write!.notes, "4.1.000")).toEqual(["C4", "E4", "G4", "B4"]);
  });

  it("alternates each chord's sixth chord on beats 1 and 3 with its diminished on 2 and 4", () => {
    const { write } = rewritten(withNotes(struck("C4 E4 G4 B4", 0)), asked({ method: "barry_harris_chords" }));

    expect(write?.summary).toBe("Barry Harris's sixth and diminished: Cmaj7 → C6 and Bdim7 at 1.1.000");
    const beat = (n: number) => pitchesAt(write!.notes, `1.${n}.000`);
    expect([beat(1), beat(2), beat(3), beat(4)]).toEqual([beat(1), beat(2), beat(1), beat(2)]);
    expect(beat(2).map((name) => name.replace(/\d/, ""))).toEqual(expect.arrayContaining(["B", "D", "F", "G#"]));
  });

  it("keeps the alternation on the bar's beats when a chord starts on beat 2, opening on the sixth chord", () => {
    const { write } = rewritten(withNotes(struck("C4 E4 G4 B4", BEAT, 3 * BEAT)), asked({ method: "barry_harris_chords" }));

    const starts = [...new Set(write!.notes.split("\n").map((line) => line.split(" ")[0]))];
    expect(starts).toEqual(["1.2.000", "1.4.000"]);
    expect(write!.notes).toContain("1.2.000 C4 1/2");
  });

  it("gives each rewritten chord the loudness of the chord it replaces", () => {
    const loud = struck("G3 B3 D4 F4", BAR).map((each) => ({ ...each, velocity: 110 }));
    const { write } = rewritten(withNotes([...struck("D4 F4 A4 C5", 0), ...loud]), asked());

    expect(write!.notes.split("\n").filter((line) => line.startsWith("2.1.000")).every((line) => line.includes("v110"))).toBe(true);
  });

  it("takes the top sounding note as the melody, and takes out held notes under it but never a sung one", () => {
    const pad = [note(48, 0, BAR), note(55, 0, BAR), note(52, 0, BAR, "oh")];
    const melody = [note(72, BEAT, BEAT), note(74, 2 * BEAT, BEAT)];
    const { write, told } = rewritten(withNotes([...pad, ...melody]), asked({ method: "barry_harris_melody" }));

    expect(write?.summary).toBe("Barry Harris's sixth and diminished: 2 melody notes harmonised with C6 and Bdim7");
    expect(pitchesAt(write!.notes, "1.1.000")).toEqual(["E3"]);
    expect(told).toContain("2 notes sounding under the harmonised melody taken out");
  });

  it("harmonises each melody note with the sixth chord or the diminished under it, keeping the melody and its lyric", () => {
    const melody = [note(69, 0, BEAT, "la"), note(74, BEAT, BEAT), note(73, 2 * BEAT, BEAT)];
    const { write, told } = rewritten(withNotes(melody), asked({ method: "barry_harris_melody" }));

    expect(write?.summary).toBe("Barry Harris's sixth and diminished: 2 melody notes harmonised with C6 and Bdim7");
    expect(pitchesAt(write!.notes, "1.1.000").sort()).toEqual(["A4", "C4", "E4", "G4"].sort());
    expect(write!.notes).toContain('1.1.000 A4 1/4 v90 "la"');
    expect(pitchesAt(write!.notes, "1.3.000")).toEqual(["C#5"]);
    expect(told).toContain("1.3.000 C#5: left alone (not in the C sixth diminished scale)");
  });

  it("leads F in with C7 in the second half of the C bar, keeping the C as played: | C C7 | F |", () => {
    const { write } = rewritten(withNotes([...struck("C4 E4 G4", 0), ...struck("F4 A4 C5", BAR)]), asked({ method: "applied_dominants", key: "" }));

    expect(write?.summary).toBe("Applied dominants: C → C C7 at 1.1.000");
    expect(write!.notes).toContain("1.1.000 C4 1/2");
    expect(pitchesAt(write!.notes, "1.1.000")).toEqual(["C4", "E4", "G4"]);
    expect(pitchesAt(write!.notes, "1.3.000").map((name) => name.replace(/\d/, "")).sort()).toEqual(["A#", "C", "E", "G"]);
    expect(pitchesAt(write!.notes, "2.1.000")).toEqual(["F4", "A4", "C5"]);
  });

  it("leaves a chord already led in by its dominant and says why", () => {
    const { write, told } = rewritten(withNotes([...struck("G3 B3 D4 F4", 0), ...struck("C4 E4 G4", BAR)]), asked({ method: "applied_dominants", key: "" }));

    expect(write).toBeNull();
    expect(told).toContain("2.1.000 C: left alone (already led in by its dominant, G7)");
  });

  it("turns the four chords before the last C into the gospel iii–vi–ii–V, naming the method on the card", () => {
    const chords = ["C4 E4 G4", "F4 A4 C5", "A3 C4 E4", "D4 F4 A4", "G3 B3 D4", "C4 E4 G4"].flatMap((names, bar) => struck(names, bar * BAR));
    const { write } = rewritten(withNotes(chords), asked({ method: "gospel_turnaround", endBar: 6 }));

    expect(write?.summary).toBe("Gospel turnaround (iii–vi–ii–V): F Am Dm G → Em7 Am7 Dm7 G7 at 2.1.000, arriving at C at 6.1.000");
    expect(pitchesAt(write!.notes, "1.1.000")).toEqual(["C4", "E4", "G4"]);
    expect(pitchesAt(write!.notes, "3.1.000").map((name) => name.replace(/\d/, "")).sort()).toEqual(["A", "C", "E", "G"]);
    expect(pitchesAt(write!.notes, "6.1.000")).toEqual(["C4", "E4", "G4"]);
  });

  it("refuses the gospel turnaround in a minor key", () => {
    expect(rewrittenWrite(withNotes(twoFiveOne), asked({ method: "gospel_turnaround", key: "Am" }))).toEqual({ refusal: expect.stringContaining("major key") });
  });

  it("asks for a key when the project has none", () => {
    expect(rewrittenWrite(withNotes(twoFiveOne), asked({ method: "negative_harmony", key: "" }))).toEqual({
      refusal: expect.stringContaining("the project has no key"),
    });
  });
});

describe("what Claude asks for", () => {
  it("takes the bars, a method and a key", () => {
    expect(rewriteAsked({ track: "Keys", start_bar: 1, end_bar: 2, method: "tritone_sub", key: "" })).toEqual({
      request: { track: "Keys", startBar: 1, endBar: 2, method: "tritone_sub", key: "" },
    });
    expect(rewriteAsked({ track: "Keys", start_bar: 1, end_bar: 2, method: "reharm", key: "" })).toEqual({ refusal: expect.stringContaining("method must be one of") });
    expect(rewriteAsked({ track: "Keys", start_bar: 1, end_bar: 2, method: "tritone_sub", key: "H" })).toEqual({ refusal: expect.stringContaining("key must be") });
  });
});
