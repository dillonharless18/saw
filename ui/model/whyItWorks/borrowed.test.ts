import { describe, expect, it } from "vitest";
import { chordFrom } from "../../testing/chordsForTests";
import { borrowedChords } from "./borrowed";
import { MODAL_MIXTURE } from "./sources";

const C = { tonic: 0, minor: false };
const borrowedOf = (symbol: string, key = C) => borrowedChords([{ chord: chordFrom(symbol), startTick: 0 }], key).map(({ outside }) => outside);

describe(`a chord borrowed from the parallel minor, after ${MODAL_MIXTURE.chapter}`, () => {
  it("is found on iv, bVI, bVII, bIII, i and ii half-diminished in a major key, with the notes outside the key", () => {
    expect(borrowedOf("Fm")).toEqual([[8]]);
    expect(borrowedOf("Ab")).toEqual([[8, 3]]);
    expect(borrowedOf("Bb")).toEqual([[10]]);
    expect(borrowedOf("Eb")).toEqual([[3, 10]]);
    expect(borrowedOf("Cm")).toEqual([[3]]);
    expect(borrowedOf("Dm7b5")).toEqual([[8]]);
  });

  it("is not found on the key's own chords, on chords from neither mode, or in a minor key", () => {
    for (const symbol of ["C", "Dm7", "Em", "F", "G7", "Am", "Bdim"]) expect(borrowedOf(symbol)).toEqual([]);
    for (const symbol of ["D7", "E", "Db"]) expect(borrowedOf(symbol)).toEqual([]);
    expect(borrowedOf("Gm"), "a minor v is more likely a tonicization").toEqual([]);
    expect(borrowedOf("F", { tonic: 9, minor: true })).toEqual([]);
  });
});
