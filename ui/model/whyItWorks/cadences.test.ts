import { describe, expect, it } from "vitest";
import { chordFrom } from "../../testing/chordsForTests";
import { cadenceAtTheEnd, twoFiveOnes } from "./cadences";
import type { PlacedChord } from "./progression";
import { CADENCES, TWO_FIVE_ONE } from "./sources";

const placed = (...symbols: readonly string[]): PlacedChord[] => symbols.map((symbol, at) => ({ chord: chordFrom(symbol), startTick: at }));
const C = { tonic: 0, minor: false };
const A_MINOR = { tonic: 9, minor: true };
const namesOf = (found: readonly (readonly PlacedChord[])[]) => found.map((three) => three.map(({ startTick }) => startTick));

describe(`the cadence the bars end on, after ${CADENCES.chapter}`, () => {
  it("is authentic on V to I, with or without the seventh, in major and in minor", () => {
    expect(cadenceAtTheEnd(placed("F", "G", "C"), C)).toMatchObject({ kind: "authentic" });
    expect(cadenceAtTheEnd(placed("G7", "Cmaj7"), C)).toMatchObject({ kind: "authentic" });
    expect(cadenceAtTheEnd(placed("E7", "Am"), A_MINOR)).toMatchObject({ kind: "authentic" });
  });

  it("is half when the bars end on V", () => {
    expect(cadenceAtTheEnd(placed("C", "F", "G"), C)).toMatchObject({ kind: "half" });
    expect(cadenceAtTheEnd(placed("Am", "E"), A_MINOR)).toMatchObject({ kind: "half" });
  });

  it("is none on IV to I, on a minor v, or on a lone chord", () => {
    expect(cadenceAtTheEnd(placed("F", "C"), C)).toBeNull();
    expect(cadenceAtTheEnd(placed("Gm", "C"), C)).toBeNull();
    expect(cadenceAtTheEnd(placed("C", "Gm"), C)).toBeNull();
    expect(cadenceAtTheEnd(placed("G"), C)).toBeNull();
  });

  it("is none on V to a minor i in a major key", () => {
    expect(cadenceAtTheEnd(placed("G", "Cm"), C)).toBeNull();
  });
});

describe(`a ii–V–I, after ${TWO_FIVE_ONE.chapter}`, () => {
  it("is found with its sevenths, or a 6 chord for the I, anywhere in the bars", () => {
    expect(namesOf(twoFiveOnes(placed("Dm7", "G7", "Cmaj7"), C))).toEqual([[0, 1, 2]]);
    expect(namesOf(twoFiveOnes(placed("Am7", "Dm7", "G7", "C6", "F"), C))).toEqual([[1, 2, 3]]);
  });

  it("is not named on triads, which the source doesn't name one", () => {
    expect(twoFiveOnes(placed("Dm", "G", "C"), C)).toEqual([]);
    expect(twoFiveOnes(placed("Dm7", "G7", "C7"), C)).toEqual([]);
  });

  it("is found in minor with a half-diminished ii", () => {
    expect(namesOf(twoFiveOnes(placed("Bm7b5", "E7", "Am7"), A_MINOR))).toEqual([[0, 1, 2]]);
  });

  it("is not found when a chord's root or quality differs", () => {
    expect(twoFiveOnes(placed("Dm7", "G7", "Am7"), C)).toEqual([]);
    expect(twoFiveOnes(placed("D7", "G7", "C"), C)).toEqual([]);
    expect(twoFiveOnes(placed("Em7", "A7", "Dmaj7"), C)).toEqual([]);
  });
});
