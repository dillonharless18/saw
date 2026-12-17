import { describe, expect, it } from "vitest";
import { chordName, chordNamed, chordOf, fourTones, type Chord } from "./chords";

const read = (symbol: string): Chord => {
  const read = chordOf(symbol);
  if ("refused" in read) throw new Error(read.refused);
  return read.chord;
};

describe("chord symbols", () => {
  it("read a root, a quality and a bass", () => {
    expect(chordName(read("Dm7"))).toBe("Dm7");
    expect(chordName(read("Bbmaj7"))).toBe("Bbmaj7");
    expect(chordName(read("F#ø"))).toBe("F#m7b5");
    expect(chordName(read("C/E"))).toBe("C/E");
    expect(read("C/E").bass).toBe(4);
  });

  it("refuse what they can't read, and a foreign bass under a four-note chord", () => {
    expect(chordOf("H7")).toHaveProperty("refused");
    expect(chordOf("Cblah")).toHaveProperty("refused");
    expect(chordOf("Cmaj7/D")).toHaveProperty("refused");
    expect(chordOf("C/D")).toHaveProperty("chord");
  });

  it("keep four tones: a big chord leaves out its fifth, then its root; a triad doubles its root or takes its bass", () => {
    expect(fourTones(read("C13")).sort((a, b) => a - b)).toEqual([2, 4, 9, 10]);
    expect(fourTones(read("Cmaj9")).sort((a, b) => a - b)).toEqual([0, 2, 4, 11]);
    expect(fourTones(read("C"))).toEqual([0, 0, 4, 7]);
    expect(fourTones(read("C/D"))).toEqual([2, 0, 4, 7]);
  });

  it("are named from the notes heard, the bass taken as the root first", () => {
    expect(chordName(chordNamed([2, 5, 9, 0], 2)!)).toBe("Dm7");
    expect(chordName(chordNamed([9, 0, 4, 7], 0)!)).toBe("C6");
    expect(chordName(chordNamed([0, 4, 7], 4)!)).toBe("C/E");
    expect(chordNamed([0, 1, 2], 0)).toBeNull();
  });
});
