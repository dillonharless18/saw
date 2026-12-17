import { describe, expect, it } from "vitest";
import { chordName, chordOf, QUALITIES, type Chord } from "./chords";
import { substitutionsFor } from "./families";

const read = (symbol: string): Chord => {
  const read = chordOf(symbol);
  if ("refused" in read) throw new Error(read.refused);
  return read.chord;
};

const namesFor = (symbol: string) => substitutionsFor(read(symbol)).map((each) => chordName(each.chord));

describe("chords that can stand in for a chord", () => {
  it("come from its own family", () => {
    expect(namesFor("C")).toEqual(expect.arrayContaining(["Cmaj7", "C6", "C6/9", "Cadd9"]));
    expect(namesFor("Am")).toEqual(expect.arrayContaining(["Am7", "Am9", "Am6"]));
    expect(namesFor("G7")).toEqual(expect.arrayContaining(["G9", "G13", "G7sus4"]));
  });

  it("include the dominant a flat fifth away, and the altered dominants for a V", () => {
    expect(namesFor("G7")).toEqual(expect.arrayContaining(["Db7", "G7#5", "G7b5", "Abm6"]));
  });

  it("pair a minor 6 with the half-diminished chord of the same notes", () => {
    expect(namesFor("Am6")).toContain("F#m7b5");
    expect(namesFor("F#m7b5")).toContain("Am6");
  });

  it("never offer the chord itself, and each comes with its reason", () => {
    for (const quality of QUALITIES) {
      const chord: Chord = { root: 0, quality, bass: null };
      for (const each of substitutionsFor(chord)) {
        expect(chordName(each.chord)).not.toBe(chordName(chord));
        expect(each.why.length).toBeGreaterThan(20);
      }
    }
  });
});
