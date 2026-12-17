import { describe, expect, it } from "vitest";
import { chordOf, fourTones, toneClassesOf, type Chord } from "./chords";
import { pitchClassOf, pitchesOf } from "./pitches";
import { DEFAULT_RANGES, fretsText, guitarFrets, HIGHEST_FRET, MUTED, STANDARD_TUNING, twoHandsReach, voicingsOf, WIDEST_FRET_SPAN, type Instrument } from "./voicings";

const read = (symbol: string): Chord => {
  const read = chordOf(symbol);
  if ("refused" in read) throw new Error(read.refused);
  return read.chord;
};

const SYMBOLS = ["Dm7", "G7", "Cmaj7", "F#m7b5", "C", "Am", "C13", "Bbmaj9", "Ebdim7", "C/E"];
const INSTRUMENTS: readonly Instrument[] = ["any", "keyboard", "guitar"];

describe("the voicings of a chord", () => {
  it("hold only the chord's notes, all of its kept tones, within the range", () => {
    for (const symbol of SYMBOLS) {
      const chord = read(symbol);
      const kept = fourTones(chord);
      for (const instrument of INSTRUMENTS) {
        const range = DEFAULT_RANGES[instrument];
        const voicings = voicingsOf(kept, instrument, range, chord.bass);
        expect(voicings.length, `${symbol} on ${instrument}`).toBeGreaterThan(0);
        for (const { pitches } of voicings) {
          expect(pitches).toHaveLength(4);
          expect(pitches.every((pitch) => toneClassesOf(chord).includes(pitchClassOf(pitch)) || pitchClassOf(pitch) === chord.bass)).toBe(true);
          expect(new Set(pitches.map(pitchClassOf))).toEqual(new Set(kept));
          expect(pitches.every((pitch) => pitch >= range.lowest && pitch <= range.highest)).toBe(true);
        }
      }
    }
  });

  it("report the V-System group of every voicing of four different notes", () => {
    const voicings = voicingsOf(fourTones(read("Cmaj7")), "any", DEFAULT_RANGES.any);
    expect(voicings.every((voicing) => voicing.group !== null)).toBe(true);
    expect(new Set(voicings.map((voicing) => voicing.group))).toEqual(new Set([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14]));
  });

  it("on guitar, put one note on each string used, rising string by string, with the fretted notes within four frets", () => {
    for (const symbol of SYMBOLS) {
      for (const { pitches, frets } of voicingsOf(fourTones(read(symbol)), "guitar", DEFAULT_RANGES.guitar, read(symbol).bass)) {
        expect(frets).not.toBeNull();
        const played = (frets ?? []).map((fret, string) => ({ fret, string })).filter(({ fret }) => fret !== MUTED);
        expect(played.map(({ fret, string }) => STANDARD_TUNING[string] + fret)).toEqual(pitches);
        expect(played.every(({ fret }) => fret <= HIGHEST_FRET)).toBe(true);
        const fretted = played.map(({ fret }) => fret).filter((fret) => fret > 0);
        expect(fretted.length === 0 || Math.max(...fretted) - Math.min(...fretted) <= WIDEST_FRET_SPAN).toBe(true);
      }
    }
  });

  it("finds the shape with the smallest stretch, then the lowest on the neck, using open strings where they fit", () => {
    expect(fretsText(guitarFrets(pitchesOf("C3 G3 B3 E4")) ?? [])).toBe("x-3-x-0-0-0");
    expect(fretsText(guitarFrets(pitchesOf("Eb3 Bb3 D4 G4")) ?? [])).toBe("x-x-1-3-3-3");
    expect(guitarFrets(pitchesOf("C3 D3 E3 F3"))).toBeNull();
  });

  it("on keyboard, fit two hands of an octave each", () => {
    expect(twoHandsReach(pitchesOf("C3 G3 E4 B4"))).toBe(true);
    expect(twoHandsReach(pitchesOf("C2 D3 E5 B5"))).toBe(false);
    expect(voicingsOf(fourTones(read("Cmaj7")), "keyboard", DEFAULT_RANGES.keyboard).every(({ pitches }) => twoHandsReach(pitches))).toBe(true);
  });

  it("keep a triad's doubled root apart by octaves and its voices within an octave of each other", () => {
    for (const { pitches, group } of voicingsOf(fourTones(read("C")), "any", DEFAULT_RANGES.any)) {
      expect(group).toBeNull();
      expect(pitches.every((pitch, at) => at === 0 || (pitch > pitches[at - 1] && pitch - pitches[at - 1] <= 12))).toBe(true);
    }
  });

  it("put a slash chord's bass lowest", () => {
    expect(voicingsOf(fourTones(read("C/E")), "any", DEFAULT_RANGES.any, 4).every(({ pitches }) => pitchClassOf(pitches[0]) === 4)).toBe(true);
  });
});
