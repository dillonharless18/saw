import { describe, expect, it } from "vitest";
import type { NoteView } from "../bridge";
import { findingsStillTrue, type Finding } from "./findings";

const note = (noteId: number, lyric: string): NoteView => ({ clipId: 1, noteId, trackId: 7, pitch: 60, startTick: noteId * 480, durationTicks: 480, velocity: 100, lyric });

const finding = (notes: readonly NoteView[], trackId = 7): Finding => ({ checker: "test", trackId, notes, bar: 1, beat: 1, about: "the", what: "", why: "" });

describe("a checker's findings as the marks show them", () => {
  it("stay while their notes are as they were checked", () => {
    const notes = [note(1, "the"), note(2, "sky")];
    expect(findingsStillTrue([finding([notes[0]])], 7, notes)).toHaveLength(1);
  });

  it("go once a note of theirs is moved, resung or removed, or another track is shown", () => {
    const checked = finding([note(1, "the")]);
    expect(findingsStillTrue([checked], 7, [{ ...note(1, "the"), startTick: 0 + 240 }])).toEqual([]);
    expect(findingsStillTrue([checked], 7, [note(1, "a")])).toEqual([]);
    expect(findingsStillTrue([checked], 7, [])).toEqual([]);
    expect(findingsStillTrue([checked], 8, [note(1, "the")])).toEqual([]);
  });
});
