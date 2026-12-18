import { describe, expect, it } from "vitest";
import { EVERY_KEY } from "./degrees";
import { findSchemata, momentsOf, readingsOf, type Sounding } from "./find";
import { rootName } from "../voicing/chords";
import type { Key } from "../voicing/rewrites";
import { SCHEMATA, schemaOf, type Schema } from "./schemata";

function schemaNamed(id: string): Schema {
  const schema = schemaOf(id);
  if (!schema) throw new Error(`no schema ${id}`);
  return schema;
}

const keyNamed = ({ tonic, minor }: Key) => `${rootName(tonic)}${minor ? "m" : ""}`;

const BEAT = 960;
const BAR = 4 * BEAT;
const TWO_BARS = 2 * BAR;

const line = (pitches: readonly number[], length = BEAT, from = 0): Sounding[] => pitches.map((pitch, at) => ({ pitch, startTick: from + at * length, durationTicks: length }));

const C_MAJOR = { tonic: 0, minor: false };

const found = (melody: Sounding[], bass: Sounding[], keys = EVERY_KEY) =>
  findSchemata({ melody, bass, fromTick: 0, toTick: 64 * BAR }, SCHEMATA, keys, TWO_BARS).map(({ schema, key }) => `${schema.name} in ${keyNamed(key)}`);

const prinnerIn = (tonic: number) => ({ melody: [69, 67, 65, 64].map((pitch) => pitch + tonic), bass: [53, 52, 50, 48].map((pitch) => pitch + tonic) });

describe("finding galant schemata", () => {
  it("finds a Prinner, 6 5 4 3 over 4 3 2 1, in C, the same notes as a stepwise Romanesca in F", () => {
    const { melody, bass } = prinnerIn(0);
    expect(found(line(melody), line(bass))).toEqual(["Prinner in C", "Romanesca (the stepwise kind) in F"]);
  });

  it("finds a Prinner in any key, as transposed", () => {
    const inEb = prinnerIn(3);
    const inFSharp = prinnerIn(6);
    const inB = prinnerIn(11);
    expect(found(line(inEb.melody), line(inEb.bass))).toEqual(["Prinner in Eb", "Romanesca (the stepwise kind) in Ab"]);
    expect(found(line(inFSharp.melody), line(inFSharp.bass))).toEqual(["Prinner in F#", "Romanesca (the stepwise kind) in B"]);
    expect(found(line(inB.melody), line(inB.bass))).toEqual(["Romanesca (the stepwise kind) in E", "Prinner in B"]);
  });

  it("finds a Prinner in another rhythm: stages a bar apart, the melody ornamented and the bass arriving off the beat", () => {
    const melody = [
      { pitch: 81, startTick: 0, durationTicks: BEAT * 2 },
      { pitch: 83, startTick: BEAT * 2, durationTicks: BEAT },
      { pitch: 81, startTick: BEAT * 3, durationTicks: BEAT },
      { pitch: 79, startTick: BAR, durationTicks: BAR },
      { pitch: 77, startTick: 2 * BAR, durationTicks: BAR / 2 },
      { pitch: 76, startTick: 2 * BAR + BAR / 2, durationTicks: BAR / 2 },
    ];
    const bass = [
      { pitch: 41, startTick: 0, durationTicks: BAR },
      { pitch: 40, startTick: BAR + BEAT / 2, durationTicks: BAR - BEAT / 2 },
      { pitch: 38, startTick: 2 * BAR, durationTicks: BAR / 2 },
      { pitch: 36, startTick: 2 * BAR + BAR / 2, durationTicks: BAR / 2 },
    ];
    expect(found(melody, bass)).toEqual(["Prinner in C", "Romanesca (the stepwise kind) in F"]);
  });

  it("finds none when the bass goes elsewhere between two stages", () => {
    const melody = line([69, 67, 67, 65, 64]);
    const bass = line([53, 52, 43, 50, 48]);
    expect(found(melody, bass)).toEqual([]);
  });

  it("finds none when the stages are more than two bars apart", () => {
    const { melody, bass } = prinnerIn(0);
    expect(found(line(melody, 3 * BAR), line(bass, 3 * BAR))).toEqual([]);
  });

  it("finds one track's top and bottom notes, when melody and bass are the same notes", () => {
    const { melody, bass } = prinnerIn(0);
    const both = [...line(melody), ...line(bass)];
    expect(found(both, both)).toEqual(["Prinner in C", "Romanesca (the stepwise kind) in F"]);
  });

  it("finds the sequences and the pedal by their own altered notes", () => {
    const monte = found(line([70, 69, 72, 71]), line([52, 53, 54, 55]), [C_MAJOR]);
    const fonte = found(line([67, 65, 65, 64]), line([49, 50, 47, 48]), [C_MAJOR]);
    const quiescenza = found(line([70, 69, 71, 72]), line([48, 48, 48, 48]), [C_MAJOR]);
    expect([monte, fonte, quiescenza]).toEqual([["Monte in C"], ["Fonte in C"], ["Quiescenza in C"]]);
  });

  it("counts the leading tone or the lowered seventh as the 7th of a minor key", () => {
    const doReMi = [schemaNamed("do_re_mi")];
    const minor = { tonic: 9, minor: true };
    const raised = findSchemata({ melody: line([69, 71, 72]), bass: line([57, 56, 57]), fromTick: 0, toTick: BAR }, doReMi, [minor], TWO_BARS);
    const lowered = findSchemata({ melody: line([69, 71, 72]), bass: line([57, 55, 57]), fromTick: 0, toTick: BAR }, doReMi, [minor], TWO_BARS);
    expect([raised.length, lowered.length]).toEqual([1, 1]);
  });

  it("takes a moment wherever either line changes, the top note of the melody and the lowest of the bass", () => {
    const melody = [
      { pitch: 72, startTick: 0, durationTicks: BAR },
      { pitch: 79, startTick: 2 * BEAT, durationTicks: BEAT },
    ];
    const bass = line([48, 43], BAR);
    expect(momentsOf({ melody, bass, fromTick: 0, toTick: BAR * 2 }).map(({ tick, top, low }) => [tick, top?.pitch ?? null, low?.pitch ?? null])).toEqual([
      [0, 72, 48],
      [2 * BEAT, 79, 48],
      [3 * BEAT, 72, 48],
      [BAR, null, 43],
    ]);
  });
});

const IN_KEYS = [0, 3, 6, 11];

const transposed = (pitches: readonly number[], by: number) => pitches.map((pitch) => pitch + by);

const romanescas = (melody: Sounding[], bass: Sounding[]) => found(melody, bass).filter((each) => each.startsWith("Romanesca"));

describe("finding the Romanesca's three basses", () => {
  const PACHELBEL_BASS = [48, 43, 45, 40];
  const STEPWISE_BASS = [48, 47, 45, 43];

  it("finds the Pachelbel kind, 1 5 6 3 in the bass, under 3 2 1 7 or 1 7 6 5, in any key, as transposed", () => {
    for (const melody of [[76, 74, 72, 71], [72, 71, 69, 67]]) {
      for (const tonic of IN_KEYS) {
        expect(romanescas(line(transposed(melody, tonic)), line(transposed(PACHELBEL_BASS, tonic))), `${melody} in ${tonic}`).toEqual([`Romanesca (the Pachelbel kind) in ${keyNamed({ tonic, minor: false })}`]);
      }
    }
  });

  it("finds the stepwise kind, 1 7 6 5 in the bass, under 3 2 1 7 or 3 5 1 3, in any key, as transposed", () => {
    for (const melody of [[76, 74, 72, 71], [76, 79, 72, 76]]) {
      for (const tonic of IN_KEYS) {
        expect(romanescas(line(transposed(melody, tonic)), line(transposed(STEPWISE_BASS, tonic))), `${melody} in ${tonic}`).toEqual([`Romanesca (the stepwise kind) in ${keyNamed({ tonic, minor: false })}`]);
      }
    }
  });

  it("finds both new kinds in another rhythm: a stage a bar, the bass in eighths, the melody ornamented and late", () => {
    const eighths = (pitches: readonly number[]) => pitches.flatMap((pitch, bar) => line(Array(8).fill(pitch), BEAT / 2, bar * BAR));
    const ornamented = (pitches: readonly number[]) =>
      pitches.flatMap((pitch, bar) => [
        { pitch: pitch + 2, startTick: bar * BAR + BEAT / 2, durationTicks: BEAT / 2 },
        { pitch, startTick: bar * BAR + BEAT, durationTicks: 3 * BEAT },
      ]);
    expect(romanescas(ornamented([78, 76, 74, 73]), eighths([50, 45, 47, 42]))).toEqual(["Romanesca (the Pachelbel kind) in D"]);
    expect(romanescas(ornamented([79, 77, 75, 74]), eighths([51, 50, 48, 46]))).toEqual(["Romanesca (the stepwise kind) in Eb"]);
  });

  it("finds Pachelbel's own opening, D A B F# under F# E D C#, as the Pachelbel kind in D", () => {
    expect(romanescas(line([78, 76, 74, 73], BAR), line([50, 45, 47, 42], BAR))).toEqual(["Romanesca (the Pachelbel kind) in D"]);
  });

  it("finds the Pachelbel kind in a minor key, as Am Em F C", () => {
    const minor = [{ tonic: 9, minor: true }];
    const lines = { melody: line([72, 71, 69, 67]), bass: line([45, 40, 41, 36]), fromTick: 0, toTick: BAR };
    expect(findSchemata(lines, [schemaNamed("romanesca_pachelbel")], minor, TWO_BARS)).toHaveLength(1);
  });

  it("finds the stepwise kind in a minor key, as the lament's A G F E under C B A G", () => {
    const minor = [{ tonic: 9, minor: true }];
    const lines = { melody: line([72, 71, 69, 67]), bass: line([57, 55, 53, 52]), fromTick: 0, toTick: BAR };
    expect(findSchemata(lines, [schemaNamed("romanesca_stepwise")], minor, TWO_BARS)).toHaveLength(1);
  });

  it("finds each new kind in one track's top and bottom notes", () => {
    const pachelbel = [...line([76, 74, 72, 71]), ...line(PACHELBEL_BASS)];
    const stepwise = [...line([76, 74, 72, 71]), ...line(STEPWISE_BASS)];
    expect(romanescas(pachelbel, pachelbel)).toEqual(["Romanesca (the Pachelbel kind) in C"]);
    expect(romanescas(stepwise, stepwise)).toEqual(["Romanesca (the stepwise kind) in C"]);
  });

  it("still finds the galant kind, 1 5 1 1 over 1 7 6 3, as before, and only that kind", () => {
    for (const tonic of IN_KEYS) {
      expect(romanescas(line(transposed([72, 79, 72, 72], tonic)), line(transposed([48, 47, 45, 40], tonic)))).toEqual([`Romanesca (the galant kind) in ${keyNamed({ tonic, minor: false })}`]);
    }
  });

  it("finds none of them when the bass takes another way", () => {
    expect(romanescas(line([76, 74, 72, 71]), line([48, 43, 41, 40]))).toEqual([]);
  });
});

describe("the same notes read two ways", () => {
  const prinnerInEb = prinnerIn(3);
  const readings = (songKey: Key | null) =>
    readingsOf(findSchemata({ melody: line(prinnerInEb.melody), bass: line(prinnerInEb.bass), fromTick: 0, toTick: BAR }, SCHEMATA, EVERY_KEY, TWO_BARS), songKey).map((group) =>
      group.map(({ schema, key }) => `${schema.name} in ${keyNamed(key)}`),
    );

  it("are told once with every reading, the one in the song's key first", () => {
    expect(readings({ tonic: 3, minor: false })).toEqual([["Prinner in Eb", "Romanesca (the stepwise kind) in Ab"]]);
    expect(readings({ tonic: 8, minor: false })).toEqual([["Romanesca (the stepwise kind) in Ab", "Prinner in Eb"]]);
  });

  it("are told once with both readings when neither is in the song's key, or the song has none", () => {
    const both = [["Prinner in Eb", "Romanesca (the stepwise kind) in Ab"]];
    expect(readings({ tonic: 0, minor: false })).toEqual(both);
    expect(readings(null)).toEqual(both);
  });
});

describe("schemata written for major keys", () => {
  it("are looked for only in major keys", () => {
    const lines = { melody: line([69, 68, 70, 72]), bass: line([48, 48, 48, 48]), fromTick: 0, toTick: BAR };
    expect(findSchemata(lines, [schemaNamed("quiescenza")], [{ tonic: 0, minor: true }], TWO_BARS)).toEqual([]);
  });
});
