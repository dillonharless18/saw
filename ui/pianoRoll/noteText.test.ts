// The worked examples here are the same ones the Rust core's notation tests
// use (crates/saw-core/tests/notation.rs), so the two stay in step.

import { describe, expect, it } from "vitest";

import { lengthName, noteText, pitchName, positionText, spanText } from "./noteText";

const FOUR_FOUR = { ticksPerBeat: 960, ticksPerBar: 3_840 };
const SIX_EIGHT = { ticksPerBeat: 480, ticksPerBar: 2_880 };
const BAR = 3_840;

describe("note names", () => {
  it("names pitches with sharps, middle C as C4", () => {
    expect([0, 60, 61, 69, 127].map(pitchName)).toEqual(["C-1", "C4", "C#4", "A4", "G9"]);
  });
});

describe("lengths", () => {
  it("names exact note values, dotted and triplet", () => {
    expect([3_840, 1_920, 480, 60].map(lengthName)).toEqual(["1/1", "1/2", "1/8", "1/64"]);
    expect([720, 1_440].map(lengthName)).toEqual(["1/8.", "1/4."]);
    expect([320, 640].map(lengthName)).toEqual(["1/8t", "1/4t"]);
  });

  it("falls back to ticks for anything else", () => {
    expect([420, 7_680, 1].map(lengthName)).toEqual(["420tk", "7680tk", "1tk"]);
  });
});

describe("positions", () => {
  it("is bar.beat.tick, counted from 1, ticks padded to three digits", () => {
    expect(positionText(0, FOUR_FOUR)).toBe("1.1.000");
    expect(positionText(2 * BAR + 960 + 5, FOUR_FOUR)).toBe("3.2.005");
    expect(positionText(BAR - 1, FOUR_FOUR)).toBe("1.4.959");
  });

  it("follows the meter", () => {
    expect(positionText(6 * 480, SIX_EIGHT)).toBe("2.1.000");
    expect(positionText(5 * 480 + 10, SIX_EIGHT)).toBe("1.6.010");
  });
});

describe("what the header says about the selection", () => {
  it("writes one note as pitch, position and length", () => {
    const note = { pitch: 60, startTick: 2 * BAR, durationTicks: 240 };
    expect(noteText(note, FOUR_FOUR)).toBe("C4 · 3.1.000 · 1/16");
  });

  it("names a hit on a drum track by its pad", () => {
    const hit = { pitch: 36, startTick: 2 * BAR, durationTicks: 240 };
    expect(noteText(hit, FOUR_FOUR, [{ pitch: 36, name: "kick" }])).toBe("kick · 3.1.000 · 1/16");
  });

  it("writes several notes as the bars they start in", () => {
    const at = (startTick: number) => ({ pitch: 60, startTick, durationTicks: 240 });
    expect(spanText([at(0), at(BAR - 1)], FOUR_FOUR)).toBe("bar 1");
    expect(spanText([at(3 * BAR), at(BAR), at(2 * BAR)], FOUR_FOUR)).toBe("bars 2 to 4");
  });
});

describe("a selection of a million notes", () => {
  it("is written as the bars it starts in", () => {
    const notes = Array.from({ length: 1_000_000 }, (_, i) => ({ pitch: 60, startTick: BAR + (i % (2 * BAR)), durationTicks: 1 }));
    expect(spanText(notes, FOUR_FOUR)).toBe("bars 2 to 3");
  });
});
