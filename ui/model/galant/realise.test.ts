import { describe, expect, it } from "vitest";
import { pitchClassOf } from "../voicing/pitches";
import { isChromatic, keyPitchClasses } from "./degrees";
import { realiseSchema, stageStarts, type Range, type Realising } from "./realise";
import { keysFor, SCHEMATA, schemaOf } from "./schemata";

const BEAT = 960;
const MELODY: Range = { lowest: 64, highest: 79 };
const BASS: Range = { lowest: 40, highest: 55 };

const prinner = schemaOf("prinner");
if (!prinner) throw new Error("no Prinner");

const asked = (changes: Partial<Realising> = {}): Realising => ({
  schema: prinner,
  key: { tonic: 0, minor: false },
  beats: 8,
  ticksPerBeat: BEAT,
  style: "held",
  ranges: { melody: MELODY, bass: BASS },
  oneTrack: false,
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

  it("keeps every note in the key and in the chosen tracks' ranges, for every schema in every key, major and minor", () => {
    for (const schema of SCHEMATA) {
      for (const key of keysFor(schema, [{ tonic: 2, minor: false }, { tonic: 9, minor: true }, { tonic: 6, minor: false }, { tonic: 10, minor: true }])) {
        const { melody, bass } = realiseSchema(asked({ schema, key }));
        const allowed = new Set(keyPitchClasses(key));
        const chromatic = (line: "melody" | "bass") => schema.stages.filter((stage) => isChromatic(stage[line])).length;
        const outOfKey = (notes: { pitch: number; startTick: number }[]) => new Set(notes.filter(({ pitch }) => !allowed.has(pitchClassOf(pitch))).map(({ startTick }) => startTick)).size;
        expect(outOfKey(melody)).toBeLessThanOrEqual(chromatic("melody"));
        expect(outOfKey(bass)).toBeLessThanOrEqual(chromatic("bass"));
        if (chromatic("melody") + chromatic("bass") === 0) expect(outOfKey([...melody, ...bass])).toBe(0);
        expect(melody.every(({ pitch }) => within(MELODY)(pitch))).toBe(true);
        expect(bass.every(({ pitch }) => within(BASS)(pitch))).toBe(true);
      }
    }
  });

  it("raises a minor key's seventh unless it steps down to the sixth", () => {
    const minor = { tonic: 9, minor: true };
    const romanesca = schemaOf("romanesca");
    const doReMi = schemaOf("do_re_mi");
    if (!romanesca || !doReMi) throw new Error("missing schemata");
    expect(realiseSchema(asked({ schema: romanesca, key: minor })).bass.map(({ pitch }) => pitchClassOf(pitch))).toEqual([9, 7, 5, 0]);
    expect(realiseSchema(asked({ schema: doReMi, key: minor, beats: 6 })).bass.map(({ pitch }) => pitchClassOf(pitch))).toEqual([9, 8, 9]);
  });

  it("puts the bass low and the melody high in one track's range", () => {
    const range = { lowest: 41, highest: 81 };
    const { melody, bass } = realiseSchema(asked({ ranges: { melody: range, bass: range }, oneTrack: true }));
    expect(bass.map(({ pitch }) => pitch)).toEqual([41, 40, 38, 36].map((pitch) => pitch + 12));
    expect(melody.map(({ pitch }) => pitch)).toEqual([81, 79, 77, 76]);
  });

  it("repeats the bass on every beat or every eighth, and holds the melody, by the style", () => {
    expect(realiseSchema(asked({ style: "beats" })).bass).toHaveLength(8);
    expect(realiseSchema(asked({ style: "eighths" })).bass).toHaveLength(16);
    expect(realiseSchema(asked({ style: "eighths" })).melody).toHaveLength(4);
  });

  it("shares beats that don't divide evenly, the later stages a beat longer", () => {
    expect(stageStarts(4, 6)).toEqual([0, 1, 3, 4, 6]);
  });
});

describe("a line wider than the range", () => {
  it("moves only the notes that don't fit by an octave, into the range", () => {
    const romanesca = schemaOf("romanesca");
    if (!romanesca) throw new Error("no Romanesca");
    const { bass } = realiseSchema(asked({ schema: romanesca, key: { tonic: 10, minor: true }, ranges: { melody: MELODY, bass: { lowest: 40, highest: 52 } } }));
    expect(bass.map(({ pitch }) => pitch)).toEqual([46, 44, 42, 49]);
  });
});
