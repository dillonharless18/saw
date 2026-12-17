import { describe, expect, it } from "vitest";
import type { NoteView, ProjectView } from "../../bridge";
import { lengthName, positionText } from "../../pianoRoll/noteText";
import { pitchesOf } from "../../testing/chordsForTests";
import { emptyProject, track } from "../../testing/fakeBridge";
import { chartAsked, fromNumbersAsked, numbersTold, numbersWrite, type FromNumbersAsked } from "./nashvilleRun";
import { pitchClassOf, pitchOf } from "./pitches";

const BEAT = emptyProject.ticksPerBeat;
const BAR = emptyProject.ticksPerBar;
const HALF_BEAT = BEAT / 2;
const SONG_BARS = 8;
const METER = { ticksPerBeat: BEAT, ticksPerBar: BAR };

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

const C_MAJOR = "C4 E4 G4";
const A_MINOR = "A3 C4 E4";
const F_MAJOR = "F3 A3 C4";
const G_MAJOR = "G3 B3 D4";

const told = (project: ProjectView, startBar = 1, endBar = 4, key = "C") => {
  const result = numbersTold(project, { track: "Keys", startBar, endBar, key });
  if ("refusal" in result) throw new Error(result.refusal);
  return result.request;
};

const written = (project: ProjectView, more: Partial<FromNumbersAsked> = {}) => {
  const result = numbersWrite(project, { track: "Keys", startBar: 1, chart: "1 6m 4 5", key: "D", ...more });
  if ("refusal" in result) throw new Error(result.refusal);
  return result.request;
};

const EIGHTH_TICKS = 480;
const SIX_EIGHT = { ticksPerBeat: EIGHTH_TICKS, ticksPerBar: 6 * EIGHTH_TICKS };
const sixEight = (notes: readonly NoteView[]): ProjectView => ({ ...withNotes(notes), ...SIX_EIGHT, lengthTicks: SONG_BARS * SIX_EIGHT.ticksPerBar });

const linesAt = (notes: string, tick: number, meter = METER) => notes.split("\n").filter((line) => line.startsWith(`${positionText(tick, meter)} `));
const classesAt = (notes: string, tick: number, meter = METER) =>
  [...new Set(linesAt(notes, tick, meter).map((line) => pitchClassOf(pitchOf(line.split(" ")[1])!)))].sort((one, other) => one - other);

const LINE = /^(\d+)\.(\d+)\.(\d+) (\S+) (\S+) v(\d+)/;
const LENGTHS = new Map([BAR, BAR - HALF_BEAT, 2 * BEAT, 2 * BEAT - HALF_BEAT, 2 * BEAT + HALF_BEAT, BEAT].map((ticks) => [lengthName(ticks), ticks]));
const notesOf = (lines: string): NoteView[] =>
  lines.split("\n").map((line) => {
    const [, bar, beat, tick, name, length] = LINE.exec(line)!;
    return note(pitchOf(name)!, (Number(bar) - 1) * BAR + (Number(beat) - 1) * BEAT + Number(tick), LENGTHS.get(length)!);
  });

describe("a track's chords in numbers", () => {
  it("reads C Am F G in C as 1 6m 4 5, with the letters beside them", () => {
    const project = withNotes([...struck(C_MAJOR, 0), ...struck(A_MINOR, BAR), ...struck(F_MAJOR, 2 * BAR), ...struck(G_MAJOR, 3 * BAR)]);
    const text = told(project);
    expect(text).toContain("1 6m 4 5");
    expect(text).toContain("C Am F G");
  });

  it("counts from the project's key when none is named", () => {
    const project = withNotes([...struck(A_MINOR, 0), ...struck(C_MAJOR, BAR)], { root: 9, scale: "minor", pitchClasses: [9, 11, 0, 2, 4, 5, 7] });
    expect(told(project, 1, 2, "")).toContain("1m b3");
  });

  it("splits a bar with two chords, and reads a chord struck again on each beat as one", () => {
    const comped = [0, 1, 2, 3].flatMap((beat) => struck(G_MAJOR, BAR + beat * BEAT, BEAT));
    const project = withNotes([...struck(C_MAJOR, 0, 2 * BEAT), ...struck(F_MAJOR, 2 * BEAT, 2 * BEAT), ...comped]);
    expect(told(project, 1, 2)).toContain("(1 4) 5");
  });

  it("reads a chord struck an eighth before the bar line and held over it as a push", () => {
    const project = withNotes([...struck(C_MAJOR, 0, BAR - HALF_BEAT), ...struck(F_MAJOR, BAR - HALF_BEAT, BAR + HALF_BEAT)]);
    expect(told(project, 1, 2)).toContain("1 ^4");
  });

  it("repeats a chord held over two bars, and writes NC for a bar where none sounds", () => {
    const project = withNotes([...struck(C_MAJOR, 0, 2 * BAR), ...struck(G_MAJOR, 3 * BAR)]);
    expect(told(project)).toContain("1 1 NC 5");
  });

  it("reads a chord struck before the bars and still sounding as that chord, not NC", () => {
    const project = withNotes([...struck(C_MAJOR, 0, 2 * BAR), ...struck(G_MAJOR, 2 * BAR)]);
    expect(told(project, 2, 3)).toContain("1 5");
    expect(told(project, 2, 2)).toContain("1");
    expect(told(project, 2, 2)).not.toContain("No chords");
  });

  it("puts a short chord struck off the beat on the beat it falls in", () => {
    const project = withNotes([...struck(C_MAJOR, 0, 3 * BEAT), ...struck(F_MAJOR, 3 * BEAT + HALF_BEAT, HALF_BEAT), ...struck(G_MAJOR, BAR)]);
    expect(told(project, 1, 2)).toContain("(1... 4.) 5");
  });

  it("reads a push onto a beat inside the bar, as written", () => {
    const { write } = written(withNotes([]), { chart: "(5 ^1) 4", key: "C" });
    expect(told(withNotes(notesOf(write.notes)), 1, 2)).toContain("(5 ^1) 4");
  });

  it("reads a push in 6/8 as an eighth note before the bar line", () => {
    const project = sixEight([...struck(C_MAJOR, 0, 5 * EIGHTH_TICKS), ...struck(F_MAJOR, 5 * EIGHTH_TICKS, 7 * EIGHTH_TICKS)]);
    expect(told(project, 1, 2)).toContain("1 ^4");
  });

  it("shows notes SAW can't name as a chord as ?, and says which", () => {
    const project = withNotes([...struck("C4 C#4 D4", 0), ...struck(G_MAJOR, BAR)]);
    const text = told(project, 1, 2);
    expect(text).toContain("? 5");
    expect(text).toContain(`${positionText(0, METER)} C4 C#4 D4`);
  });

  it("says so when the bars hold no chords", () => {
    expect(told(withNotes([note(60, 0)]))).toContain("No chords");
  });

  it("asks for a key when neither the call nor the project has one", () => {
    expect(numbersTold(withNotes(struck(C_MAJOR, 0)), { track: "Keys", startBar: 1, endBar: 1, key: "" })).toMatchObject({ refusal: expect.stringContaining("no key") });
  });
});

describe("writing a chart in numbers onto a track", () => {
  it("writes 1 6m 4 5 in D as D Bm G A, a bar each, and names the chords on the card", () => {
    const { write } = written(withNotes([]));
    expect(write.summary).toBe("From numbers in D: D Bm G A");
    expect(write).toMatchObject({ track: "Keys", startBar: 1, endBar: 4 });
    expect(classesAt(write.notes, 0)).toEqual([2, 6, 9]);
    expect(classesAt(write.notes, BAR)).toEqual([2, 6, 11]);
    expect(classesAt(write.notes, 2 * BAR)).toEqual([2, 7, 11]);
    expect(classesAt(write.notes, 3 * BAR)).toEqual([1, 4, 9]);
  });

  it("reads back what it wrote, with each chord's root in the bass unless the chart names another", () => {
    const chart = "1 6m 4/1 (5 ^b7)";
    const { write } = written(withNotes([]), { chart, key: "D" });
    expect(told(withNotes(notesOf(write.notes)), 1, 4, "D")).toContain(chart);
  });

  it("replaces the chords in those bars and keeps every other note", () => {
    const melody = note(76, BAR, BEAT, "la");
    const { write } = written(withNotes([...struck(C_MAJOR, 0), melody, ...struck(G_MAJOR, BAR)]), { chart: "4 5", key: "C" });
    expect(classesAt(write.notes, 0)).toEqual([0, 5, 9]);
    expect(linesAt(write.notes, BAR)).toContain(`${positionText(BAR, METER)} E5 1/4 v90 "la"`);
    expect(write.notes.split("\n").filter((line) => line.includes("E4"))).toEqual([]);
  });

  it("starts a pushed chord an eighth early, cutting the chord before it short", () => {
    const { write } = written(withNotes([]), { chart: "1 ^4", key: "C" });
    expect(classesAt(write.notes, BAR - HALF_BEAT)).toEqual([0, 5, 9]);
    expect(new Set(linesAt(write.notes, 0).map((line) => line.split(" ")[2]))).toEqual(new Set([lengthName(BAR - HALF_BEAT)]));
    expect(linesAt(write.notes, BAR)).toEqual([]);
  });

  it("splits a bar by its beats and writes nothing for NC", () => {
    const { write } = written(withNotes([]), { chart: "(1... 4.) NC 5", key: "C" });
    expect(classesAt(write.notes, 3 * BEAT)).toEqual([0, 5, 9]);
    expect(linesAt(write.notes, BAR)).toEqual([]);
    expect(classesAt(write.notes, 2 * BAR)).toEqual([2, 7, 11]);
  });

  it("writes a push into the very first bar on the bar line, and says so", () => {
    const { write, told } = written(withNotes([]), { chart: "^1", key: "C" });
    expect(classesAt(write.notes, 0)).toEqual([0, 4, 7]);
    expect(told).toContain("push");
  });

  it("pushes an eighth note early in 6/8 too", () => {
    const { write } = written(sixEight([]), { chart: "1 ^4", key: "C" });
    expect(classesAt(write.notes, 5 * EIGHTH_TICKS, SIX_EIGHT)).toEqual([0, 5, 9]);
  });

  it("cuts a chord held over the first bar off at its bar line, writing from the bar it was struck in", () => {
    const melody = note(72, 0, BEAT, "oh");
    const { write } = written(withNotes([...struck(C_MAJOR, 0, 2 * BAR), melody]), { startBar: 2, chart: "5", key: "C" });
    expect(write.startBar).toBe(1);
    expect(linesAt(write.notes, 0)).toContain(`${positionText(0, METER)} C5 1/4 v90 "oh"`);
    expect(new Set(linesAt(write.notes, 0).filter((line) => !line.includes('"oh"')).map((line) => line.split(" ")[2]))).toEqual(new Set([lengthName(BAR)]));
    expect(classesAt(write.notes, BAR)).toEqual([2, 7, 11]);
  });

  it("takes out a chord pushed into the first bar, and keeps one pushed into the bar after the last", () => {
    const pushedIn = withNotes([...struck(C_MAJOR, 0, BAR - HALF_BEAT), ...struck(F_MAJOR, BAR - HALF_BEAT, BAR + HALF_BEAT)]);
    const into = written(pushedIn, { startBar: 2, chart: "5", key: "C" }).write;
    expect(into.startBar).toBe(1);
    expect(linesAt(into.notes, BAR - HALF_BEAT)).toEqual([]);
    expect(classesAt(into.notes, BAR)).toEqual([2, 7, 11]);

    const pushedOut = withNotes([...struck(C_MAJOR, 0, BAR - HALF_BEAT), ...struck(F_MAJOR, BAR - HALF_BEAT, BAR + HALF_BEAT)]);
    const out = written(pushedOut, { startBar: 1, chart: "5", key: "C" }).write;
    expect(classesAt(out.notes, BAR - HALF_BEAT)).toEqual([0, 5, 9]);
    expect(new Set(linesAt(out.notes, 0).map((line) => line.split(" ")[2]))).toEqual(new Set([lengthName(BAR - HALF_BEAT)]));
  });

  it("pushes the first chord into the bar before when there is one", () => {
    const { write } = written(withNotes([...struck(C_MAJOR, 0)]), { startBar: 2, chart: "^4", key: "C" });
    expect(write.startBar).toBe(1);
    expect(classesAt(write.notes, BAR - HALF_BEAT)).toEqual([0, 5, 9]);
    expect(new Set(linesAt(write.notes, 0).map((line) => line.split(" ")[2]))).toEqual(new Set([lengthName(BAR - HALF_BEAT)]));
  });

  it("refuses a chart that runs past the song's end, or one it can't read", () => {
    const project = withNotes([]);
    expect(numbersWrite(project, { track: "Keys", startBar: 7, chart: "1 4 5", key: "C" })).toMatchObject({ refusal: expect.stringContaining("set_project") });
    expect(numbersWrite(project, { track: "Keys", startBar: 1, chart: "1 x", key: "C" })).toMatchObject({ refusal: expect.stringContaining('"x"') });
  });
});

describe("what Claude sends", () => {
  it("asks for the track, the bars or the start bar, the chart and the key", () => {
    expect(chartAsked({ track: "Keys", start_bar: 1, end_bar: 4, key: "C" })).toEqual({ request: { track: "Keys", startBar: 1, endBar: 4, key: "C" } });
    expect(chartAsked({ track: "Keys", start_bar: 1, end_bar: 4, key: "H" })).toMatchObject({ refusal: expect.stringContaining("key") });
    expect(fromNumbersAsked({ track: "Keys", start_bar: 2, chart: "1 4", key: "" })).toEqual({ request: { track: "Keys", startBar: 2, chart: "1 4", key: "" } });
    expect(fromNumbersAsked({ track: "Keys", start_bar: 0, chart: "1 4", key: "" })).toMatchObject({ refusal: expect.stringContaining("start_bar") });
    expect(fromNumbersAsked({ track: "Keys", start_bar: 1, chart: 4, key: "" })).toMatchObject({ refusal: expect.stringContaining("chart") });
  });
});
