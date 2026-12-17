import { describe, expect, it } from "vitest";
import type { NoteView } from "../../bridge";
import type { Meter } from "../lyricStress";
import { voiceLeadingCheck } from "./check";
import { RULE_SETS, type RuleId, type Rules } from "./rules";
import { voicesOf } from "./voices";

const BEAT = 480;
const METER: Meter = { ticksPerBeat: BEAT, ticksPerBar: 4 * BEAT, beatsPerBar: 4 };
const C = 0;
let nextId = 1;

const line = (trackId: number, pitches: readonly number[]): NoteView[] =>
  pitches.map((pitch, beat) => ({ clipId: 1, noteId: nextId++, trackId, pitch, startTick: beat * BEAT, durationTicks: BEAT, velocity: 100, lyric: "" }));

const parts = (byName: Readonly<Record<string, readonly number[]>>) =>
  voicesOf(Object.entries(byName).map(([name, pitches], at) => ({ id: at + 1, name, notes: line(at + 1, pitches) })));

const checked = (byName: Readonly<Record<string, readonly number[]>>, rules: Rules = RULE_SETS.common_practice, keyRoot: number | null = C) =>
  voiceLeadingCheck({ voices: parts(byName), meter: METER, keyRoot, rules });

const said = (byName: Readonly<Record<string, readonly number[]>>, rules?: Rules, keyRoot?: number | null) =>
  checked(byName, rules, keyRoot).map(({ rule, bar, beat, voices, what }) => ({ rule, bar, beat, voices, what }));

const rulesFound = (byName: Readonly<Record<string, readonly number[]>>, rules?: Rules, keyRoot?: number | null) => checked(byName, rules, keyRoot).map(({ rule }) => rule);

describe("the voice-leading checker, on textbook examples written for SAW", () => {
  it("finds parallel fifths, naming the rule, bar, beat, voices and notes", () => {
    expect(said({ S: [67, 69], B: [48, 50] })).toEqual([{ rule: "parallel_fifths", bar: 1, beat: 2, voices: ["S", "B"], what: "G4→A4 over C3→D3" }]);
  });

  it("finds parallel octaves and unisons", () => {
    expect(rulesFound({ S: [72, 74], B: [48, 50] })).toEqual(["parallel_octaves"]);
    expect(rulesFound({ S: [64, 65], A: [64, 65], B: [48, 50] })).toContain("parallel_octaves");
  });

  it("finds hidden fifths and octaves in the outer voices when the top voice leaps", () => {
    expect(said({ S: [60, 67], B: [45, 48] })).toEqual([{ rule: "hidden_fifths", bar: 1, beat: 2, voices: ["S", "B"], what: "C4→G4 over A2→C3" }]);
    expect(rulesFound({ S: [64, 72], B: [43, 48] })).toEqual(["hidden_octaves"]);
    expect(rulesFound({ S: [65, 67], B: [50, 48] })).toEqual([]);
  });

  it("finds voices crossing and overlapping", () => {
    expect(said({ A: [64, 62], T: [55, 65] }).filter(({ rule }) => rule === "voice_crossing")).toEqual([
      { rule: "voice_crossing", bar: 1, beat: 2, voices: ["A", "T"], what: "D4 is below F4" },
    ]);
    expect(said({ A: [64, 67], T: [60, 65] })).toEqual([{ rule: "voice_overlap", bar: 1, beat: 2, voices: ["A", "T"], what: "T moves to F4, past the E4 A held just before" }]);
  });

  it("finds a leap over an octave, and a large leap not followed by a step back", () => {
    expect(said({ S: [60, 76] })).toEqual([{ rule: "leap_over_octave", bar: 1, beat: 2, voices: ["S"], what: "C4→E5, 16 semitones" }]);
    expect(said({ S: [60, 69, 71] })).toEqual([{ rule: "leap_not_recovered", bar: 1, beat: 2, voices: ["S"], what: "C4→A4, then B4" }]);
    expect(said({ S: [60, 69, 67] })).toEqual([]);
  });

  it("finds a leading tone that does not rise to the tonic, in the key of the project", () => {
    expect(said({ S: [71, 69] })).toEqual([{ rule: "leading_tone", bar: 1, beat: 1, voices: ["S"], what: "B4→A4; the tonic is C" }]);
    expect(said({ S: [71, 72] })).toEqual([]);
    expect(said({ S: [71, 69] }, RULE_SETS.common_practice, null)).toEqual([]);
  });

  it("finds notes out of a singer's range in four parts, once per voice", () => {
    expect(said({ S: [81, 84, 79], A: [64, 64, 64], T: [55, 55, 55], B: [48, 50, 52] }, RULE_SETS.strict)).toEqual([
      { rule: "out_of_range", bar: 1, beat: 1, voices: ["S"], what: "A5 to C6, 2 notes; soprano range C4 to G5" },
    ]);
    expect(rulesFound({ S: [84, 86], B: [36, 38] }, RULE_SETS.strict)).not.toContain("out_of_range");
  });

  it("lets a falling scale pass through the leading tone, and starts a new line after a rest", () => {
    expect(said({ S: [72, 71, 69, 67] })).toEqual([]);
    const afterRest = [...line(1, [71]), ...line(1, [62]).map((note) => ({ ...note, startTick: 4 * BEAT }))];
    expect(voiceLeadingCheck({ voices: voicesOf([{ id: 1, name: "S", notes: afterRest }]), meter: METER, keyRoot: C, rules: RULE_SETS.strict })).toEqual([]);
  });

  it("still hears parallels when another voice moves between them", () => {
    const lead = line(1, [67, 69]);
    const bass = line(2, [48, 50]).map((note) => ({ ...note, durationTicks: BEAT / 2 }));
    const pad = [{ ...line(3, [60])[0], startTick: BEAT / 2 }];
    const voices = voicesOf([
      { id: 1, name: "Lead", notes: lead },
      { id: 2, name: "Bass", notes: bass },
      { id: 3, name: "Pad", notes: pad },
    ]);
    expect(voiceLeadingCheck({ voices, meter: METER, keyRoot: C, rules: RULE_SETS.loose }).map(({ rule }) => rule)).toEqual(["parallel_fifths"]);
  });

  it("finds nothing in a well-led I–IV–V–I in four parts", () => {
    const cadence = { S: [72, 72, 67, 64], A: [64, 65, 62, 60], T: [55, 57, 59, 55], B: [48, 53, 55, 48] };
    expect(said(cadence)).toEqual([]);
    expect(rulesFound(cadence, RULE_SETS.strict)).toEqual(["leap_not_recovered", "leap_not_recovered", "leading_tone", "hidden_fifths"]);
    expect(rulesFound(cadence, RULE_SETS.loose)).toEqual([]);
  });

  it("checks only the outer voices under loose rules", () => {
    const innerFifths = { S: [69, 71], A: [60, 62], T: [53, 55], B: [45, 43] };
    expect(said(innerFifths, RULE_SETS.common_practice, null)).toEqual([{ rule: "parallel_fifths", bar: 1, beat: 2, voices: ["A", "T"], what: "C4→D4 over F3→G3" }]);
    expect(said(innerFifths, RULE_SETS.loose, null)).toEqual([]);
  });

  it("switches rules on and off as data, with no change to the checker", () => {
    const onlyCrossing: Rules = { scopes: { voice_crossing: "every" }, recoverLeapsFrom: 8 };
    expect(rulesFound({ A: [64, 62], T: [55, 65] }, onlyCrossing)).toEqual<RuleId[]>(["voice_crossing"]);
    expect(rulesFound({ S: [67, 69], B: [48, 50] }, onlyCrossing)).toEqual([]);
  });

  it("marks the notes a finding is about", () => {
    const [found] = checked({ S: [67, 69], B: [48, 50] });
    expect(found.notes.map((note) => note.pitch)).toEqual([69, 50]);
  });
});
