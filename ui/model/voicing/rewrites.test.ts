import { describe, expect, it } from "vitest";
import { chordFrom as chord } from "../../testing/chordsForTests";
import { chordName } from "./chords";
import { pitchOf } from "./pitches";
import { barryHarrisUnder, coltraneChanges, diminishedUnder, negativeHarmony, sixthOf, tritoneSub, type Rewrite, type TimedChord } from "./rewrites";

const named = (rewrite: Rewrite) => ("chord" in rewrite ? chordName(rewrite.chord) : `left alone: ${rewrite.leftAlone}`);
const C = 0;
const D = 2;

describe("negative harmony", () => {
  const inC = negativeHarmony(C);

  it("mirrors G7 in C round the axis between Eb and E into Fm6 (Levy's iv for V)", () => {
    expect(named(inC(chord("G7")))).toBe("Fm6");
  });

  it("turns the major chords of C into their minor mirrors and Dm7 into Bb6", () => {
    expect(["C", "F", "Am", "Dm7", "Cmaj7"].map((each) => named(inC(chord(each))))).toEqual(["Cm", "Gm", "Eb", "Bb6", "Abmaj7"]);
  });

  it("mirrors a slash bass too", () => {
    expect(named(inC(chord("C/E")))).toBe("Cm/Eb");
  });

  it("moves its axis with the key", () => {
    expect(named(negativeHarmony(D)(chord("A7")))).toBe("Gm6");
  });

  it("leaves alone a chord whose mirror SAW can't name", () => {
    expect(named(inC(chord("G7#9")))).toMatch(/^left alone/);
  });
});

describe("tritone substitution", () => {
  it("swaps G7 for Db7", () => {
    expect(named(tritoneSub(chord("G7")))).toBe("Db7");
  });

  it("keeps the quality and moves a slash bass with the chord", () => {
    expect(["G9", "G7b9", "G7/B"].map((each) => named(tritoneSub(chord(each))))).toEqual(["Db9", "Db7b9", "Db7/F"]);
  });

  it("leaves a chord that isn't a dominant seventh alone and says why", () => {
    expect(named(tritoneSub(chord("Dm7")))).toBe("left alone: not a dominant seventh, so it has no tritone substitute");
    expect(named(tritoneSub(chord("G7sus4")))).toMatch(/^left alone/);
  });
});

describe("Barry Harris's sixth chords", () => {
  it("hears major chords as their 6th, minor as their minor 6th, a minor 7th and a half-diminished as the 6th chords of their thirds", () => {
    expect(["Cmaj7", "C", "Am", "Dm7", "Bm7b5"].map((each) => named(sixthOf(chord(each))))).toEqual(["C6", "C6", "Am6", "F6", "Dm6"]);
  });

  it("leaves dominants alone", () => {
    expect(named(sixthOf(chord("G7")))).toMatch(/^left alone/);
  });

  it("pairs each sixth chord with the diminished seventh a half step below its root", () => {
    expect(chordName(diminishedUnder(chord("C6")))).toBe("Bdim7");
    expect(chordName(diminishedUnder(chord("Am6")))).toBe("Abdim7");
  });

  it("harmonises a melody note of the scale with the sixth chord or the diminished, close below it", () => {
    const major = { tonic: C, minor: false };
    const under = (name: string) => {
      const found = barryHarrisUnder(pitchOf(name)!, major);
      return "pitches" in found ? found.pitches : found.leftAlone;
    };
    expect(under("A4")).toEqual([60, 64, 67, 69]);
    expect(under("D5")).toEqual([65, 68, 71, 74]);
    expect(under("C#5")).toMatch(/not in the C sixth diminished scale/);
  });

  it("uses the minor sixth in a minor key", () => {
    const found = barryHarrisUnder(pitchOf("Eb5")!, { tonic: C, minor: true });
    expect("pitches" in found && found.pitches).toEqual([67, 69, 72, 75]);
  });
});

describe("Coltrane changes", () => {
  const BEAT = 480;
  const BAR = 4 * BEAT;
  const METER = { ticksPerBeat: BEAT, ticksPerBar: BAR };
  const at = (bar: number, symbol: string, bars = 1): TimedChord => ({ startTick: bar * BAR, durationTicks: bars * BAR, chord: chord(symbol) });
  const sequence = (found: ReturnType<typeof coltraneChanges>) =>
    "into" in found ? found.into.map((each) => `${each.startTick / BEAT}:${each.chord ? chordName(each.chord) : "?"}`) : found.refused;

  it("turns Tune Up's ii–V–I into Countdown's cycle of major thirds", () => {
    const tuneUp = [at(0, "Em7"), at(1, "A7"), at(2, "Dmaj7"), at(3, "Dmaj7")];
    expect(sequence(coltraneChanges(tuneUp, METER))).toEqual(["0:Em7", "2:F7", "4:Bbmaj7", "6:Db7", "8:F#maj7", "10:A7"]);
  });

  it("takes all but the last bar of a held arrival into the cycle, as Countdown does", () => {
    const heldI = [at(0, "Em7"), at(1, "A7"), at(2, "Dmaj7", 2)];
    expect(sequence(coltraneChanges(heldI, METER))).toEqual(["0:Em7", "2:F7", "4:Bbmaj7", "6:Db7", "8:F#maj7", "10:A7", "12:Dmaj7"]);
  });

  it("refuses to run an earlier cadence into a later one", () => {
    expect(sequence(coltraneChanges([at(0, "Dm7"), at(1, "G7"), at(2, "Cmaj7"), at(3, "Fmaj7")], METER))).toMatch(/arrive at Cmaj7 before Fmaj7/);
  });

  it("leads a bare V–I in C through Ab and E", () => {
    expect(sequence(coltraneChanges([at(0, "G7", 2), at(2, "C")], METER))).toEqual(["0:Eb7", "1:Abmaj7", "3:B7", "4:Emaj7", "6:G7"]);
  });

  it("refuses without a major chord to arrive at, or without a beat for each chord", () => {
    expect(sequence(coltraneChanges([at(0, "Dm7"), at(1, "G7")], METER))).toMatch(/no major chord to arrive at/);
    expect(sequence(coltraneChanges([{ ...at(0, "G7"), durationTicks: BEAT }, { ...at(0, "C"), startTick: BEAT }], METER))).toMatch(/beat/);
  });
});
