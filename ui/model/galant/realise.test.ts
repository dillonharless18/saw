import { describe, expect, it } from "vitest";
import { pitchClassOf } from "../voicing/pitches";
import { keyPitchClasses } from "./degrees";
import type { Range } from "../voicing/voicings";
import { realiseSchema, stageStarts, type Realising } from "./realise";
import { fitsKey, SCHEMATA, schemaOf, type Schema } from "./schemata";

const BEAT = 960;
const MELODY: Range = { lowest: 64, highest: 79 };
const BASS: Range = { lowest: 40, highest: 55 };

function schemaNamed(id: string): Schema {
  const schema = schemaOf(id);
  if (!schema) throw new Error(`no schema ${id}`);
  return schema;
}

const prinner = schemaNamed("prinner");

const asked = (changes: Partial<Realising> = {}): Realising => ({
  schema: prinner,
  key: { tonic: 0, minor: false },
  beats: 8,
  ticksPerBeat: BEAT,
  style: "held",
  ranges: { melody: MELODY, bass: BASS },
  ...changes,
});

const within = ({ lowest, highest }: Range) => (pitch: number) => pitch >= lowest && pitch <= highest;

describe("writing a schema in as notes", () => {
  it("writes a Prinner in C as 6 5 4 3 over 4 3 2 1, a stage every two beats", () => {
    const { melody, bass } = realiseSchema(asked());
    expect(melody.map(({ pitch }) => pitch)).toEqual([69, 67, 65, 64]);
    expect(bass.map(({ pitch }) => pitch)).toEqual([53, 52, 50, 48]);
    expect(melody.map(({ startTick, durationTicks }) => [startTick, durationTicks])).toEqual([0, 2, 4, 6].map((beat) => [beat * BEAT, 2 * BEAT]));
  });

  it("keeps every note of the schemata without altered degrees in the key and the ranges, in major and minor keys", () => {
    const diatonic = SCHEMATA.filter((schema) => fitsKey(schema, { minor: true }));
    for (const schema of diatonic) {
      for (const key of [{ tonic: 2, minor: false }, { tonic: 6, minor: false }, { tonic: 9, minor: true }, { tonic: 10, minor: true }]) {
        const { melody, bass } = realiseSchema(asked({ schema, key }));
        const inKey = new Set(keyPitchClasses(key));
        expect([...melody, ...bass].filter(({ pitch }) => !inKey.has(pitchClassOf(pitch))), `${schema.id} in ${key.tonic}`).toEqual([]);
        expect(melody.every(({ pitch }) => within(MELODY)(pitch)) && bass.every(({ pitch }) => within(BASS)(pitch)), `${schema.id} in ${key.tonic}`).toBe(true);
      }
    }
  });

  it("writes the altered degrees of the Monte, Fonte and Quiescenza on their own pitches", () => {
    const classes = (id: string, tonic: number) => {
      const { stages } = realiseSchema(asked({ schema: schemaNamed(id), key: { tonic, minor: false } }));
      return stages.map(({ melody, bass }) => [pitchClassOf(melody), pitchClassOf(bass)]);
    };
    expect(classes("monte", 0)).toEqual([[10, 4], [9, 5], [0, 6], [11, 7]]);
    expect(classes("fonte", 2)).toEqual([[9, 3], [7, 4], [7, 1], [6, 2]]);
    expect(classes("quiescenza", 10)).toEqual([[8, 10], [7, 10], [9, 10], [10, 10]]);
  });

  it("keeps every schema in the chosen tracks' ranges", () => {
    for (const schema of SCHEMATA) {
      for (const key of [{ tonic: 2, minor: false }, { tonic: 10, minor: true }].filter((each) => fitsKey(schema, each))) {
        const { melody, bass } = realiseSchema(asked({ schema, key }));
        expect(melody.every(({ pitch }) => within(MELODY)(pitch)) && bass.every(({ pitch }) => within(BASS)(pitch)), schema.id).toBe(true);
      }
    }
  });

  it("raises a minor key's seventh unless it steps down to the sixth", () => {
    const minor = { tonic: 9, minor: true };
    const romanesca = schemaNamed("romanesca");
    const doReMi = schemaNamed("do_re_mi");
    expect(realiseSchema(asked({ schema: romanesca, key: minor })).bass.map(({ pitch }) => pitchClassOf(pitch))).toEqual([9, 7, 5, 0]);
    expect(realiseSchema(asked({ schema: doReMi, key: minor, beats: 6 })).bass.map(({ pitch }) => pitchClassOf(pitch))).toEqual([9, 8, 9]);
  });

  it("repeats the bass on every beat or every eighth, and holds the melody, by the style", () => {
    expect(realiseSchema(asked({ style: "beats" })).bass).toHaveLength(8);
    expect(realiseSchema(asked({ style: "eighths" })).bass).toHaveLength(16);
    expect(realiseSchema(asked({ style: "eighths" })).melody).toHaveLength(4);
  });

  it("writes eighths as eighth notes in any meter", () => {
    const sixEight = realiseSchema(asked({ beats: 6, ticksPerBeat: BEAT / 2, style: "eighths" }));
    expect(new Set(sixEight.bass.map(({ durationTicks }) => durationTicks))).toEqual(new Set([BEAT / 2]));
  });

  it("shares beats that don't divide evenly, the later stages a beat longer", () => {
    expect(stageStarts(4, 6)).toEqual([0, 1, 3, 4, 6]);
  });
});

describe("a line wider than the range", () => {
  it("moves only the notes that don't fit by an octave, into the range", () => {
    const { bass } = realiseSchema(asked({ schema: schemaNamed("romanesca"), key: { tonic: 10, minor: true }, ranges: { melody: MELODY, bass: { lowest: 40, highest: 52 } } }));
    expect(bass.map(({ pitch }) => pitch)).toEqual([46, 44, 42, 49]);
  });
});
