import { describe, expect, it } from "vitest";
import { BASS, BEAT, HALF_BEAT, line, noteOn } from "../../testing/whyPassages";
import { syncopations } from "./syncopation";
import { SYNCOPATION } from "./sources";

const METER = { ticksPerBeat: BEAT };
const BAR_SPAN = { fromTick: 0, toTick: 4 * BEAT };
const C2 = 36;

describe(`syncopation on a track, after ${SYNCOPATION.chapter}`, () => {
  it("is a note struck off the beat and held over the next beat, with nothing struck on that beat", () => {
    const notes = [noteOn(BASS, C2, 0, HALF_BEAT), ...line(BASS, "C2 C2 C2", HALF_BEAT)];

    expect(syncopations(notes, METER, BAR_SPAN)).toEqual([HALF_BEAT, BEAT + HALF_BEAT, 2 * BEAT + HALF_BEAT]);
  });

  it("is not a note on the beat, nor one a little late on it", () => {
    expect(syncopations([noteOn(BASS, C2, 0, 2 * BEAT), noteOn(BASS, C2, 2 * BEAT + BEAT / 16, 2 * BEAT)], METER, BAR_SPAN)).toEqual([]);
  });

  it("is not an off-beat note that ends by the next beat", () => {
    expect(syncopations([noteOn(BASS, C2, HALF_BEAT, HALF_BEAT)], METER, BAR_SPAN)).toEqual([]);
  });

  it("is not an off-beat note held over a beat that another note is struck on", () => {
    expect(syncopations([noteOn(BASS, C2, HALF_BEAT, BEAT), noteOn(BASS, 43, BEAT, HALF_BEAT)], METER, BAR_SPAN)).toEqual([]);
  });

  it("is not one pushed note alone: the source asks for notes in a row", () => {
    expect(syncopations([noteOn(BASS, C2, 0, 3 * BEAT + HALF_BEAT), noteOn(BASS, C2, 3 * BEAT + HALF_BEAT, BEAT)], METER, BAR_SPAN)).toEqual([]);
  });

  it("counts only notes struck in the bars asked about", () => {
    expect(syncopations([noteOn(BASS, C2, 4 * BEAT + HALF_BEAT, BEAT), noteOn(BASS, C2, 5 * BEAT + HALF_BEAT, BEAT)], METER, BAR_SPAN)).toEqual([]);
  });
});
