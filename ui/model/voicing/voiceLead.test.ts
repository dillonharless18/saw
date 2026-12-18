import { describe, expect, it } from "vitest";
import { chordFrom, pitchesOf } from "../../testing/chordsForTests";
import { fourTones } from "./chords";
import { voiceEvents, type ChordEvent } from "./voiceChordsRun";
import { ANY_VOICING, candidatesFor, firstVoicing, largestMove, movingLine, STEP, voicingAfter, voicingsInTurn, type Choices, type ChordToVoice } from "./voiceLead";
import { DEFAULT_RANGES, voicingsOf, type Voicing } from "./voicings";

const read = chordFrom;

const toVoice = (symbol: string): ChordToVoice => ({ tones: fourTones(read(symbol)), bass: read(symbol).bass });

const TICKS_PER_BEAT = 960;
const BAR = 4 * TICKS_PER_BEAT;

const eventOf = (symbol: string, at: number, played: readonly number[] | null): ChordEvent => ({
  startTick: at * BAR,
  durationTicks: BAR,
  velocity: 90,
  chord: read(symbol),
  tones: fourTones(read(symbol)),
  played: played ? [...played] : null,
  notes: [],
});

const voiceLead = (symbols: readonly string[], start: Voicing, choices: Choices): (Voicing | null)[] =>
  voiceEvents(
    symbols.map((symbol, at) => eventOf(symbol, at, at === 0 ? start.pitches : null)),
    choices,
    "smooth",
    TICKS_PER_BEAT,
  ).map(({ steps }) => (steps.length > 0 ? ({ pitches: steps[0] } as Voicing) : null));

const anyVoicing: Choices = { instrument: "any", range: DEFAULT_RANGES.any, fits: () => true };

describe("voice-leading a progression", () => {
  it("over ii–V–I moves no voice more than a step wherever such a choice is playable, from every close and drop-2 start", () => {
    const symbols = ["Dm7", "G7", "Cmaj7"];
    const twoFiveOne = symbols.map(toVoice);
    for (const instrument of ["any", "keyboard", "guitar"] as const) {
      const choices: Choices = { instrument, range: DEFAULT_RANGES[instrument], fits: () => true };
      const starts = voicingsOf(twoFiveOne[0].tones, instrument, choices.range).filter(
        (voicing) => (voicing.group === 1 || voicing.group === 2) && voicing.pitches[0] >= choices.range.lowest + 2 && voicing.pitches[3] <= choices.range.highest - 2,
      );
      expect(starts.length).toBeGreaterThan(0);
      for (const start of starts) {
        const led = voiceLead(symbols, start, choices);
        led.slice(1).forEach((voicing, at) => {
          const from = (led[at] as Voicing).pitches;
          expect(voicing, `${start.pitches} on ${instrument}`).not.toBeNull();
          const stepwise = candidatesFor(twoFiveOne[at + 1], choices).some((candidate) => largestMove(from, candidate.pitches) <= STEP);
          expect(stepwise || instrument === "guitar", `a stepwise choice exists for ${instrument}`).toBe(true);
          if (!stepwise) return;
          expect(largestMove(from, (voicing as Voicing).pitches), `${from} to ${voicing?.pitches} on ${instrument}`).toBeLessThanOrEqual(STEP);
        });
      }
    }
  });

  it("keeps the notes two chords share where it can", () => {
    const start = firstVoicing(toVoice("Dm7"), anyVoicing, pitchesOf("D4 F4 A4 C5"));
    const [, g7] = voiceLead(["Dm7", "G7"], start as Voicing, anyVoicing);
    expect(g7?.pitches).toEqual(pitchesOf("D4 F4 G4 B4"));
  });

  it("keeps to the voicings the style allows when any of them is in reach", () => {
    const closeOnly: Choices = { ...anyVoicing, fits: (voicing) => voicing.group === 2 };
    const start = firstVoicing(toVoice("Dm7"), closeOnly, null) as Voicing;
    expect(start.group).toBe(2);
    const groups = voiceEvents(["Dm7", "G7", "Cmaj7"].map((symbol, at) => eventOf(symbol, at, at === 0 ? start.pitches : null)), closeOnly, "smooth", TICKS_PER_BEAT).map(({ voicing }) => voicing?.group);
    expect(groups).toEqual([2, 2, 2]);
  });

  it("starts from the chord as it is played when that already fits, or else compact and near the middle of the range", () => {
    expect(firstVoicing(toVoice("Cmaj7"), anyVoicing, pitchesOf("G3 C4 E4 B4"))?.pitches).toEqual(pitchesOf("G3 C4 E4 B4"));
    const middle = firstVoicing(toVoice("Cmaj7"), anyVoicing, null) as Voicing;
    const centre = middle.pitches.reduce((sum, pitch) => sum + pitch, 0) / 4;
    expect(Math.abs(centre - 66)).toBeLessThanOrEqual(3);
    expect(middle.group).toBe(1);
  });
});

describe("voicings in turn", () => {
  it("leads each chord from the voicing before it, the first from the chord given before them all", () => {
    const before = pitchesOf("C4 E4 G4 B4");
    const chords = ["Dm7", "G7", "Cmaj7"].map(toVoice);
    const led = chords.reduce<number[][]>((voiced, chord) => [...voiced, voicingAfter(voiced.at(-1) ?? before, chord, ANY_VOICING)?.pitches ?? []], []);
    expect(voicingsInTurn(chords, before, ANY_VOICING)).toEqual(led);
  });

  it("starts from nothing when no chord is given before them", () => {
    expect(voicingsInTurn([toVoice("Cmaj7")], null, ANY_VOICING)).toEqual([voicingAfter(null, toVoice("Cmaj7"), ANY_VOICING)?.pitches]);
  });

  it("is none at all when any chord has no voicing that fits", () => {
    const fitsNothing: Choices = { ...ANY_VOICING, range: { lowest: 60, highest: 62 } };
    expect(voicingsInTurn([toVoice("Dm7"), toVoice("G7")], null, fitsNothing)).toBeNull();
  });

  it("is an empty list for no chords", () => {
    expect(voicingsInTurn([], null, ANY_VOICING)).toEqual([]);
  });
});

describe("a moving line inside a held chord", () => {
  it("steps the inner voice holding the root down by half steps while the others hold: minor, minor-major 7, minor 7, minor 6", () => {
    expect(movingLine(pitchesOf("A3 A4 C5 E5"), read("Am"))).toEqual(["A3 A4 C5 E5", "A3 G#4 C5 E5", "A3 G4 C5 E5", "A3 F#4 C5 E5"].map(pitchesOf));
    expect(movingLine(pitchesOf("C3 C4 E4 G4"), read("C"))).toEqual(["C3 C4 E4 G4", "C3 B3 E4 G4", "C3 Bb3 E4 G4", "C3 A3 E4 G4"].map(pitchesOf));
  });

  it("moves only an inner voice, never the top line or the bass", () => {
    expect(movingLine(pitchesOf("A3 C4 E4 A4"), read("Am"))).toEqual([pitchesOf("A3 C4 E4 A4")]);
  });

  it("stops before the line would reach the voice below it", () => {
    expect(movingLine(pitchesOf("C3 G3 A3 C4"), read("Am"))).toEqual(["C3 G3 A3 C4"].map(pitchesOf));
  });

  it("leaves other chords held as they are", () => {
    expect(movingLine(pitchesOf("C4 E4 G4 B4"), read("Cmaj7"))).toEqual([pitchesOf("C4 E4 G4 B4")]);
  });
});
