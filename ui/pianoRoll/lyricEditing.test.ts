import { describe, expect, it } from "vitest";

import type { NoteView } from "../bridge";
import { firstInTime, lyricChange, MAX_LYRIC_BYTES, neighbourNote, withinLyricBytes } from "./lyricEditing";

const note = (noteId: number, startTick: number, pitch = 60, lyric = ""): NoteView => ({
  clipId: 1,
  noteId,
  trackId: 1,
  pitch,
  startTick,
  durationTicks: 240,
  velocity: 100,
  lyric,
});

const twin = note(1, 0, 60, "twin");
const kle = note(2, 480, 62, "kle");
const chordLow = note(3, 960, 55);
const chordHigh = note(4, 960, 67);
const melody = [kle, chordLow, twin, chordHigh];

describe("the note a lyric box moves on to", () => {
  it("is the next note in time, the higher first where notes start together", () => {
    expect(neighbourNote(melody, twin, "next")).toBe(kle);
    expect(neighbourNote(melody, kle, "next")).toBe(chordHigh);
    expect(neighbourNote(melody, chordHigh, "next")).toBe(chordLow);
  });

  it("is the one before going back", () => {
    expect(neighbourNote(melody, chordLow, "previous")).toBe(chordHigh);
    expect(neighbourNote(melody, kle, "previous")).toBe(twin);
  });

  it("is none past either end", () => {
    expect(neighbourNote(melody, chordLow, "next")).toBeNull();
    expect(neighbourNote(melody, twin, "previous")).toBeNull();
  });

  it("starts from the earliest of the notes chosen", () => {
    expect(firstInTime([chordLow, kle, chordHigh])).toBe(kle);
    expect(firstInTime([])).toBeNull();
  });
});

describe("a lyric typed in the box", () => {
  it("sets the note's lyric when it differs, trimmed", () => {
    expect(lyricChange(twin, " star ")).toEqual({ type: "setLyrics", notes: [{ clipId: 1, noteId: 1, lyric: "star" }] });
  });

  it("clears the lyric when emptied", () => {
    expect(lyricChange(twin, "")).toEqual({ type: "setLyrics", notes: [{ clipId: 1, noteId: 1, lyric: "" }] });
  });

  it("changes nothing when it is the lyric the note has", () => {
    expect(lyricChange(twin, "twin ")).toBeNull();
    expect(lyricChange(chordLow, "  ")).toBeNull();
  });

  it("stops at the bytes a note holds, never splitting a character", () => {
    expect(withinLyricBytes("a".repeat(MAX_LYRIC_BYTES + 4))).toBe("a".repeat(MAX_LYRIC_BYTES));
    expect(withinLyricBytes("き".repeat(11))).toBe("き".repeat(10));
    expect(withinLyricBytes("twinkle")).toBe("twinkle");
  });

  it("is kept to one line", () => {
    expect(withinLyricBytes("twin\tkle\n")).toBe("twinkle");
  });
});
