import { describe, expect, it } from "vitest";

import { lengthName, noteText, pitchName, positionText, positionTyped, spanText } from "./noteText";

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

describe("a typed position", () => {
  const LENGTH = 8 * BAR;

  it("reads bar.beat.tick as positionText writes it, beat and tick optional", () => {
    expect(positionTyped("3.2.240", FOUR_FOUR, LENGTH)).toEqual({ tick: 2 * BAR + 960 + 240 });
    expect(positionTyped(" 3.2 ", FOUR_FOUR, LENGTH)).toEqual({ tick: 2 * BAR + 960 });
    expect(positionTyped("3", FOUR_FOUR, LENGTH)).toEqual({ tick: 2 * BAR });
    expect(positionTyped(positionText(5 * BAR + 1_234, FOUR_FOUR), FOUR_FOUR, LENGTH)).toEqual({ tick: 5 * BAR + 1_234 });
  });

  it("reaches the song's end and not past it", () => {
    expect(positionTyped("9", FOUR_FOUR, LENGTH)).toEqual({ tick: LENGTH });
    expect(positionTyped("9.1.001", FOUR_FOUR, LENGTH)).toEqual({ refused: "The song ends at 9.1.000." });
  });

  it("refuses in words what isn't a position, or a beat or tick the meter doesn't have", () => {
    expect(positionTyped("soon", FOUR_FOUR, LENGTH)).toEqual({ refused: "\u201csoon\u201d isn't a position: type bar.beat.tick, like 3.2.000." });
    expect(positionTyped("0.1", FOUR_FOUR, LENGTH)).toEqual({ refused: "Bars start at 1." });
    expect(positionTyped("2.5", FOUR_FOUR, LENGTH)).toEqual({ refused: "A bar has beats 1 to 4." });
    expect(positionTyped("2.0", FOUR_FOUR, LENGTH)).toEqual({ refused: "A bar has beats 1 to 4." });
    expect(positionTyped("2.6.000", SIX_EIGHT, LENGTH)).toEqual({ tick: 2_880 + 5 * 480 });
    expect(positionTyped("2.1.960", FOUR_FOUR, LENGTH)).toEqual({ refused: "A beat has ticks 000 to 959." });
  });
});
