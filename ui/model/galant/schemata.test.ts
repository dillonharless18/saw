import { describe, expect, it } from "vitest";
import { OCTAVE, pitchClassOf, type PitchClass } from "../voicing/pitches";
import type { Key } from "../voicing/rewrites";
import { realiseSchema } from "./realise";
import { fitsKey, harmonyIn, SCHEMATA, schemaOf, type Schema } from "./schemata";

const A_MINOR: Key = { tonic: 9, minor: true };
const C_MAJOR: Key = { tonic: 0, minor: false };

function schemaNamed(id: string): Schema {
  const schema = schemaOf(id);
  if (!schema) throw new Error(`no schema ${id}`);
  return schema;
}

const MAJOR_STEPS = [0, 2, 4, 5, 7, 9, 11];
const MINOR_STEPS = [0, 2, 3, 5, 7, 8, 10];
const ROMAN = ["i", "ii", "iii", "iv", "v", "vi", "vii"];
const NUMERAL = /^(i{1,3}|iv|vi{0,2}|v)(o?)(6\/5|4\/3|6|)$/i;
const BASS_OF_FIGURE: Readonly<Record<string, number>> = { "": 0, "6": 1, "6/5": 1, "4/3": 2 };
const SEVENTH_CHORD_FIGURES = new Set(["6/5", "4/3"]);
const LEADING_TONE = 11;

interface Chord {
  tones: PitchClass[];
  bass: PitchClass;
}

function chordOf(numeral: string, key: Key): Chord {
  const read = NUMERAL.exec(numeral);
  if (!read) throw new Error(`not a numeral this test reads: ${numeral}`);
  const [, roman, diminished, figure] = read;
  const degree = ROMAN.indexOf(roman.toLowerCase()) + 1;
  const major = roman === roman.toUpperCase();
  const leadingToneChord = degree === 7 && diminished !== "";
  const rootStep = leadingToneChord ? LEADING_TONE : (key.minor ? MINOR_STEPS : MAJOR_STEPS)[degree - 1];
  const root = key.tonic + rootStep;
  const third = root + (major ? 4 : 3);
  const fifth = root + (diminished ? 6 : 7);
  const seventh = SEVENTH_CHORD_FIGURES.has(figure) ? [root + (diminished ? 9 : 10)] : [];
  const tones = [root, third, fifth, ...seventh].map(pitchClassOf);
  return { tones, bass: tones[BASS_OF_FIGURE[figure]] };
}

const offeredInMinor = SCHEMATA.filter((schema) => fitsKey(schema, A_MINOR));
const everyKey = (minor: boolean): Key[] => Array.from({ length: OCTAVE }, (_, tonic) => ({ tonic, minor }));

describe("a schema's typical harmony, in the key it is in", () => {
  it("is the major-key numerals in a major key, as before", () => {
    expect(SCHEMATA.map((schema) => harmonyIn(schema, C_MAJOR).join(", "))).toEqual([
      "I, V6, I",
      "I, V6, vi, I6",
      "I, V, vi, iii",
      "I, V6, vi, iii6",
      "I, V4/3, V6/5, I",
      "IV, I6, viio6, I",
      "V6/5 of IV, IV, V6/5 of V, V",
      "V6/5 of ii, ii, V6/5, I",
      "V7/IV over the tonic, IV6/4, viiø7 over the tonic, I",
    ]);
  });

  it("is told in a minor key as a musician would: i, v, VI, III for the Pachelbel kind", () => {
    expect(Object.fromEntries(offeredInMinor.map((schema) => [schema.id, harmonyIn(schema, A_MINOR).join(", ")]))).toEqual({
      do_re_mi: "i, V6, i",
      romanesca: "i, v6, VI, i6",
      romanesca_pachelbel: "i, v, VI, III",
      romanesca_stepwise: "i, v6, VI, III6",
      meyer: "i, V4/3, V6/5, i",
      prinner: "iv, i6, viio6, i",
    });
  });

  it("has a minor-key chord on every stage of a schema or on none, and none for the Monte, Fonte and Quiescenza", () => {
    for (const schema of SCHEMATA) {
      expect(new Set(schema.stages.map((stage) => stage.harmony.minor === null)).size, schema.id).toBe(1);
    }
    expect(SCHEMATA.filter((schema) => !fitsKey(schema, A_MINOR)).map((schema) => schema.id)).toEqual(["monte", "fonte", "quiescenza"]);
    expect(() => harmonyIn(schemaNamed("monte"), A_MINOR)).toThrow("the Monte is written in major keys only");
  });

  it("names the chord of the notes SAW writes for each stage, bass and melody, in every key the schema is offered in", () => {
    for (const minor of [false, true]) {
      for (const schema of SCHEMATA.filter((each) => fitsKey(each, A_MINOR))) {
        for (const key of everyKey(minor)) {
          const { stages } = realiseSchema({ schema, key, beats: schema.stages.length, ticksPerBeat: 960, style: "held", ranges: { melody: { lowest: 60, highest: 84 }, bass: { lowest: 36, highest: 60 } } });
          harmonyIn(schema, key).forEach((numeral, at) => {
            const chord = chordOf(numeral, key);
            const where = `${schema.id} stage ${at + 1} (${numeral}) with the tonic on ${key.tonic}${minor ? ", minor" : ""}`;
            expect(pitchClassOf(stages[at].bass), where).toBe(chord.bass);
            expect(chord.tones, where).toContain(pitchClassOf(stages[at].melody));
          });
        }
      }
    }
  });

  it("names the Pachelbel kind's second chord by the seventh its own notes hold: v, as Am Em F C", () => {
    expect(harmonyIn(schemaNamed("romanesca_pachelbel"), A_MINOR)[1]).toBe("v");
    expect(harmonyIn(schemaNamed("do_re_mi"), A_MINOR)[1]).toBe("V6");
  });
});
