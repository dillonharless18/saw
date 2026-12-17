import { describe, expect, it } from "vitest";
import { chordFrom } from "../../testing/chordsForTests";
import { chordName } from "./chords";
import { chartNamed, chordOfNumber, fromNumbers, numberOf, toNumbers, type Chart, type Charted } from "./nashville";
import { letterClassOf } from "./pitches";

const C = letterClassOf("C", "");
const D = letterClassOf("D", "");
const A = letterClassOf("A", "");
const FOUR = 4;

const whole = (symbol: string, more: Partial<Charted> = {}): Charted => ({ sounding: { chord: chordFrom(symbol) }, beats: FOUR, push: false, diamond: false, ...more });
const part = (symbol: string, beats: number, more: Partial<Charted> = {}): Charted => ({ ...whole(symbol, more), beats });
const bars = (...symbols: string[]): Chart => symbols.map((symbol) => [whole(symbol)]);

const read = (text: string, tonic = C, beatsPerBar = FOUR): Chart => {
  const chart = fromNumbers(text, tonic, beatsPerBar);
  if ("refused" in chart) throw new Error(chart.refused);
  return chart.chart;
};

const number = (text: string, tonic = C) => {
  const found = chordOfNumber(text, tonic);
  if ("refused" in found) throw new Error(found.refused);
  return found.chord;
};

describe("Nashville numbers for one chord", () => {
  it("counts the root from the key's tonic and marks a minor chord with m", () => {
    expect(["C", "Am", "F", "G", "Dm7", "Em", "G7", "Bm7b5", "Fmaj7"].map((symbol) => numberOf(chordFrom(symbol), C))).toEqual(["1", "6m", "4", "5", "2m7", "3m", "57", "7m7b5", "4maj7"]);
  });

  it("names roots outside the key with flats, and the tritone as #4", () => {
    expect(["Bb", "Eb", "Ab", "Db", "F#m7b5"].map((symbol) => numberOf(chordFrom(symbol), C))).toEqual(["b7", "b3", "b6", "b2", "#4m7b5"]);
  });

  it("writes a slash bass as a number too", () => {
    expect(numberOf(chordFrom("F/C"), C)).toBe("4/1");
    expect(numberOf(chordFrom("G/B"), C)).toBe("5/7");
    expect(numberOf(chordFrom("C/Bb"), C)).toBe("1/b7");
  });

  it("counts a minor key from its own tonic", () => {
    expect(["Am", "C", "G", "E7", "Dm"].map((symbol) => numberOf(chordFrom(symbol), A))).toEqual(["1m", "b3", "b7", "57", "4m"]);
  });

  it("round-trips chords outside the key and slash chords in any key", () => {
    for (const text of ["b7", "4/1", "5/7", "b3maj7", "#4m7b5", "1/b7", "b6", "2m7", "16/9", "5sus4", "1/3", "b2"]) {
      for (const tonic of [C, D, letterClassOf("E", "b")]) expect(numberOf(number(text, tonic), tonic)).toBe(text);
    }
  });

  it("reads a dash as minor and a sharp or flat on any degree", () => {
    expect(chordName(number("6-"))).toBe("Am");
    expect(chordName(number("6-7"))).toBe("Am7");
    expect(chordName(number("#5"))).toBe("Ab");
    expect(chordName(number("b5"))).toBe("F#");
  });

  it("refuses what is not a number chord, saying what one looks like", () => {
    for (const text of ["8", "Am", "1x", "4/8"]) expect(chordOfNumber(text, C)).toMatchObject({ refused: expect.stringContaining(text) });
  });
});

describe("a chart in numbers", () => {
  it("C Am F G in C is 1 6m 4 5, and the same chart in D is D Bm G A", () => {
    expect(toNumbers(bars("C", "Am", "F", "G"), C)).toBe("1 6m 4 5");
    expect(chartNamed(read("1 6m 4 5", D))).toBe("D Bm G A");
  });

  it("lays the bars out four to a line", () => {
    expect(toNumbers(bars("C", "Am", "F", "G", "C", "Bb", "F/C", "C"), C)).toBe("1 6m 4 5\n1 b7 4/1 1");
  });

  it("puts a bar of two or more chords in brackets, sharing it evenly, or counting beats with dots", () => {
    expect(toNumbers([[part("C", 2), part("F", 2)], [whole("G")]], C)).toBe("(1 4) 5");
    expect(toNumbers([[part("C", 3), part("F", 1)]], C)).toBe("(1... 4.)");
    expect(read("(1 4) 5")).toEqual([[part("C", 2), part("F", 2)], [whole("G")]]);
    expect(read("(1... 4.)")).toEqual([[part("C", 3), part("F", 1)]]);
    expect(read("(1 4 5)", C, 6)).toEqual([[part("C", 2), part("F", 2), part("G", 2)]]);
  });

  it("marks a push with ^ and a held chord with a diamond, <1>", () => {
    const chart: Chart = [[whole("C", { diamond: true })], [whole("F", { push: true })], [part("G", 2), part("C", 2, { push: true })]];
    expect(toNumbers(chart, C)).toBe("<1> ^4 (5 ^1)");
    expect(read("<1> ^4 (5 ^1)")).toEqual(chart);
    expect(read("^<5>")).toEqual([[whole("G", { push: true, diamond: true })]]);
  });

  it("writes a bar with no chord as NC, and one SAW can't name as ?", () => {
    const chart: Chart = [[{ sounding: { noChord: true }, beats: FOUR, push: false, diamond: false }], [{ sounding: { unnamed: "C4 C#4 D4" }, beats: FOUR, push: false, diamond: false }]];
    expect(toNumbers(chart, C)).toBe("NC ?");
    expect(chartNamed(chart)).toBe("NC ?");
    expect(read("NC 1")[0]).toEqual([{ sounding: { noChord: true }, beats: FOUR, push: false, diamond: false }]);
  });

  it("reads bar lines and line breaks as spaces", () => {
    expect(chartNamed(read("| 1 6m |\n 4 5 |"))).toBe("C Am F G");
  });

  it("refuses a chart it can't read, saying where and why", () => {
    expect(fromNumbers("1 (4 5", C, FOUR)).toMatchObject({ refused: expect.stringContaining("bracket") });
    expect(fromNumbers("(1.. 4.)", C, FOUR)).toMatchObject({ refused: expect.stringContaining("4 beats") });
    expect(fromNumbers("(1 4 5)", C, FOUR)).toMatchObject({ refused: expect.stringContaining("dots") });
    expect(fromNumbers("(1.. 4)", C, FOUR)).toMatchObject({ refused: expect.stringContaining("dots") });
    expect(fromNumbers("1.. 4", C, FOUR)).toMatchObject({ refused: expect.stringContaining("1..") });
    expect(fromNumbers("<1 4", C, FOUR)).toMatchObject({ refused: expect.stringContaining("<1") });
    expect(fromNumbers("1 Am", C, FOUR)).toMatchObject({ refused: expect.stringContaining("Am") });
    expect(fromNumbers(" ", C, FOUR)).toMatchObject({ refused: expect.stringContaining("empty") });
    expect(fromNumbers("1 ?", C, FOUR)).toMatchObject({ refused: expect.stringContaining("?") });
  });
});
