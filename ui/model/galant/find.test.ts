import { describe, expect, it } from "vitest";
import { EVERY_KEY } from "./degrees";
import { findSchemata, momentsOf, type Sounding } from "./find";
import { SCHEMATA, schemaOf } from "./schemata";

const BEAT = 960;
const BAR = 4 * BEAT;
const TWO_BARS = 2 * BAR;

const line = (pitches: readonly number[], length = BEAT, from = 0): Sounding[] => pitches.map((pitch, at) => ({ pitch, startTick: from + at * length, durationTicks: length }));

const C_MAJOR = { tonic: 0, minor: false };

const found = (melody: Sounding[], bass: Sounding[], keys = EVERY_KEY) =>
  findSchemata({ melody, bass, fromTick: 0, toTick: 64 * BAR }, SCHEMATA, keys, TWO_BARS).map(({ schema, key }) => `${schema.name} ${key.tonic}${key.minor ? "m" : ""}`);

const prinnerIn = (tonic: number) => ({ melody: [69, 67, 65, 64].map((pitch) => pitch + tonic), bass: [53, 52, 50, 48].map((pitch) => pitch + tonic) });

describe("finding galant schemata", () => {
  it("finds a Prinner, 6 5 4 3 over 4 3 2 1, in C", () => {
    const { melody, bass } = prinnerIn(0);
    expect(found(line(melody), line(bass))).toEqual(["Prinner 0"]);
  });

  it("finds a Prinner in any key, as transposed", () => {
    for (const tonic of [3, 6, 11]) {
      const { melody, bass } = prinnerIn(tonic);
      expect(found(line(melody), line(bass))).toEqual([`Prinner ${tonic}`]);
    }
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
    expect(found(melody, bass)).toEqual(["Prinner 0"]);
  });

  it("finds none when the bass goes elsewhere between two stages", () => {
    const { melody } = prinnerIn(0);
    const bass = line([53, 52, 43, 50, 48]);
    expect(found(line([...melody.slice(0, 2), 67, ...melody.slice(2)]), bass)).toEqual([]);
  });

  it("finds none when the stages are more than two bars apart", () => {
    const { melody, bass } = prinnerIn(0);
    expect(found(line(melody, 3 * BAR), line(bass, 3 * BAR))).toEqual([]);
  });

  it("finds one track's top and bottom notes, when melody and bass are the same notes", () => {
    const { melody, bass } = prinnerIn(0);
    const both = [...line(melody), ...line(bass)];
    expect(found(both, both)).toEqual(["Prinner 0"]);
  });

  it("finds the sequences and the pedal by their own altered notes", () => {
    const monte = found(line([70, 69, 72, 71]), line([52, 53, 54, 55]), [C_MAJOR]);
    const fonte = found(line([67, 65, 65, 64]), line([49, 50, 47, 48]), [C_MAJOR]);
    const quiescenza = found(line([70, 69, 71, 72]), line([48, 48, 48, 48]), [C_MAJOR]);
    expect([monte, fonte, quiescenza]).toEqual([["Monte 0"], ["Fonte 0"], ["Quiescenza 0"]]);
  });

  it("counts the leading tone or the lowered seventh as the 7th of a minor key", () => {
    const doReMi = schemaOf("do_re_mi");
    const minor = { tonic: 9, minor: true };
    const raised = findSchemata({ melody: line([69, 71, 72]), bass: line([57, 56, 57]), fromTick: 0, toTick: BAR }, doReMi ? [doReMi] : [], [minor], TWO_BARS);
    const lowered = findSchemata({ melody: line([69, 71, 72]), bass: line([57, 55, 57]), fromTick: 0, toTick: BAR }, doReMi ? [doReMi] : [], [minor], TWO_BARS);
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

describe("schemata written for major keys", () => {
  it("are looked for only in major keys", () => {
    const quiescenza = schemaOf("quiescenza");
    const lines = { melody: line([69, 68, 70, 72]), bass: line([48, 48, 48, 48]), fromTick: 0, toTick: BAR };
    expect(findSchemata(lines, quiescenza ? [quiescenza] : [], [{ tonic: 0, minor: true }], TWO_BARS)).toEqual([]);
  });
});
