import { describe, expect, it } from "vitest";

import { createFakeBridge } from "../testing/fakeBridge";
import { BLICKS_PER_QUARTER } from "./fakeSynthesizerV";
import { copyForSynthesizerV, PART_FOR_SYNTHESIZER_V, PART_FROM_SYNTHESIZER_V, partForSynthesizerV, partFromSynthesizerV, type SingerPart } from "./part";

const TICKS_PER_QUARTER = 960;

const VERSE: SingerPart = {
  track: "Vox Hook",
  tempoBpm: 96,
  language: "spanish",
  notes: [
    { pitch: 67, startTick: 0, durationTicks: 480, lyric: "co" },
    { pitch: 69, startTick: 480, durationTicks: 480, lyric: "ra" },
    { pitch: 71, startTick: 960, durationTicks: 1920, lyric: "zón" },
  ],
};

describe("a part copied for Synthesizer V", () => {
  it("is a heading line, then the track, tempo, language and each note's pitch, ticks and syllable, with SAW's ticks per quarter", () => {
    const [heading, body] = partForSynthesizerV(VERSE, TICKS_PER_QUARTER).split("\n");

    expect(heading).toBe(PART_FOR_SYNTHESIZER_V);
    expect(JSON.parse(body)).toEqual({ version: 1, ticksPerQuarter: TICKS_PER_QUARTER, ...VERSE });
  });

  it("goes on the clipboard through the bridge", async () => {
    const bridge = createFakeBridge();

    await copyForSynthesizerV(bridge, VERSE, TICKS_PER_QUARTER);

    expect(bridge.copied).toEqual([partForSynthesizerV(VERSE, TICKS_PER_QUARTER)]);
  });
});

describe("a part Synthesizer V sends back", () => {
  const sentBack = (body: object) => `${PART_FROM_SYNTHESIZER_V}\n${JSON.stringify(body)}`;

  it("comes back in SAW's ticks, each note with the language it sings in", () => {
    const text = sentBack({
      version: 1,
      blicksPerQuarter: BLICKS_PER_QUARTER,
      track: "Vox Hook",
      tempoBpm: 96,
      notes: [{ pitch: 67, onsetBlicks: BLICKS_PER_QUARTER / 2, durationBlicks: BLICKS_PER_QUARTER, lyric: "co", language: "" }],
    });

    expect(partFromSynthesizerV(text, TICKS_PER_QUARTER)).toEqual({
      track: "Vox Hook",
      tempoBpm: 96,
      notes: [{ pitch: 67, startTick: 480, durationTicks: 960, lyric: "co", language: "" }],
    });
  });

  it("is nothing when the text is something else, another version, or broken", () => {
    expect(partFromSynthesizerV("mi corazón late por ti", TICKS_PER_QUARTER)).toBeNull();
    expect(partFromSynthesizerV(sentBack({ version: 2, blicksPerQuarter: BLICKS_PER_QUARTER, track: "", tempoBpm: 96, notes: [] }), TICKS_PER_QUARTER)).toBeNull();
    expect(partFromSynthesizerV(`${PART_FROM_SYNTHESIZER_V}\n{"version":1,`, TICKS_PER_QUARTER)).toBeNull();
    expect(partFromSynthesizerV(sentBack({ version: 1, track: "", tempoBpm: 96, notes: [] }), TICKS_PER_QUARTER)).toBeNull();
    expect(partFromSynthesizerV(partForSynthesizerV(VERSE, TICKS_PER_QUARTER), TICKS_PER_QUARTER)).toBeNull();
  });
});
