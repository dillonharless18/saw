import { describe, expect, it } from "vitest";
import type { NoteView } from "../bridge";
import type { Finding } from "../model/findings";
import type { KeptStressCheck } from "../model/stressMarks";
import { markedNotes, stillKept, stressChecksAfter, withFindingsFor } from "./useChecks";

const note = (noteId: number, trackId = 1): NoteView => ({ clipId: 1, noteId, trackId, pitch: 60, startTick: noteId * 480, durationTicks: 480, velocity: 100, lyric: "la" });
const finding = (checker: string, trackId: number, notes: readonly NoteView[]): Finding => ({ checker, trackId, notes, bar: 1, beat: 1, about: "la", what: "", why: "" });

describe("findings kept for the marks", () => {
  it("are replaced by a new check of the same checker on the same track, and kept for the others", () => {
    const stressOnOne = finding("lyric stress", 1, [note(1)]);
    const stressOnTwo = finding("lyric stress", 2, [note(5, 2)]);
    const otherOnOne = finding("counterpoint", 1, [note(2)]);
    const fresh = finding("lyric stress", 1, [note(3)]);
    expect(withFindingsFor([stressOnOne, stressOnTwo, otherOnOne], "lyric stress", [1], [fresh])).toEqual([stressOnTwo, otherOnOne, fresh]);
    expect(withFindingsFor([stressOnOne], "lyric stress", [1], [])).toEqual([]);
  });

  it("mark the notes of the findings still true on the track shown", () => {
    const notes = [note(1), note(2)];
    const findings = [finding("lyric stress", 1, [notes[0], notes[1]]), finding("lyric stress", 1, [{ ...notes[0], lyric: "old" }])];
    expect(markedNotes(findings, 1, notes)).toEqual([
      { clipId: 1, noteId: 1 },
      { clipId: 1, noteId: 2 },
    ]);
    expect(markedNotes(findings, 2, notes)).toEqual([]);
  });
});

describe("findings of a check over several tracks", () => {
  it("replace that checker's findings on each track checked, and keep the rest", () => {
    const onOne = finding("voice leading", 1, [note(1)]);
    const onTwo = finding("voice leading", 2, [note(5, 2)]);
    const onThree = finding("voice leading", 3, [note(6, 3)]);
    expect(withFindingsFor([onOne, onTwo, onThree], "voice leading", [1, 2], [])).toEqual([onThree]);
  });
});

describe("kept stress checks after a re-check", () => {
  const check = (trackId: number, words: string): KeptStressCheck => ({
    trackId,
    asked: { track: "Vocals", startBar: 0, endBar: 0, language: "en", words },
    words: [],
    answers: new Map(),
    places: new Map(),
    splits: new Map(),
    beneath: new Map(),
    judgedWith: "[]",
    findings: [],
    choices: [],
  });

  it("takes the new check, or drops one whose words no longer line up, only where the re-checked one is still kept", () => {
    const one = check(1, "the sky");
    const two = check(2, "the sea");
    const newer = check(2, "the sea again");
    const oneAgain = { ...check(1, "the sky"), judgedWith: "marked" };
    const checks = new Map([
      [1, one],
      [2, newer],
    ]);
    const again = [
      [one, oneAgain],
      [two, null],
    ] as const;

    expect(stillKept(checks, again)).toEqual([[one, oneAgain]]);
    expect(stressChecksAfter(checks, again)).toEqual(new Map([[1, oneAgain], [2, newer]]));
    expect(stressChecksAfter(checks, [[newer, null]])).toEqual(new Map([[1, one]]));
  });
});
