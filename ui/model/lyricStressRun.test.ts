import { describe, expect, it } from "vitest";
import type { NoteView, ProjectView } from "../bridge";
import { emptyProject, track } from "../testing/fakeBridge";
import { checkLyricStress, stressCheckAsked, WHOLE_TRACK, type StressCheckAsked } from "./lyricStressRun";
import { chainOf, known, UNKNOWN, type StressSource } from "./wordStress/port";
import { spanishRules } from "./wordStress/spanish";

const BEAT = emptyProject.ticksPerBeat;
const BAR = emptyProject.ticksPerBar;

let nextId = 1;
const sung = (lyric: string, startTick: number, durationTicks: number): NoteView => ({
  clipId: 1,
  noteId: nextId++,
  trackId: 1,
  pitch: 60,
  startTick,
  durationTicks,
  velocity: 100,
  lyric,
});

const withNotes = (notes: readonly NoteView[]): ProjectView => ({ ...emptyProject, tracks: [track(1, "Vocals"), track(2, "Bass")], trackId: 2, notes: [...notes] });

const asked = (more: Partial<StressCheckAsked> = {}): StressCheckAsked => ({ track: "Vocals", startBar: WHOLE_TRACK, endBar: WHOLE_TRACK, language: "en", words: "", ...more });

const fakeEnglish: StressSource = {
  name: "fake English",
  stressOf: async (word, language) => {
    const words: Record<string, ReturnType<typeof known>["stresses"]> = { the: ["unstressed"], sky: ["primary"], singing: ["primary", "unstressed"] };
    return language === "en" && words[word] ? known("fake English", words[word]) : UNKNOWN;
  },
};

describe("checking a track's lyric stress", () => {
  it("joins the syllables on the notes into words and tells what it finds", async () => {
    const project = withNotes([sung("the", 0, 2 * BEAT), sung("sky", 2 * BEAT, 2 * BEAT), sung("sing", BAR, BEAT), sung("ing", BAR + BEAT, BEAT)]);
    const { told, findings } = await checkLyricStress(project, asked(), fakeEnglish);
    expect(told.split("\n")[0]).toBe(`Checked 3 sung words on Vocals, bars 1 to ${emptyProject.lengthBars}: 1 stress mismatch.`);
    expect(told).toContain(`bar 1 beat 1 "the": weak word on the bar's first beat, held 2 beats`);
    expect(findings).toEqual([expect.objectContaining({ trackId: 1, about: "the" })]);
  });

  it("checks a Spanish line by the Spanish spelling rules", async () => {
    const project = withNotes([sung("ca", BEAT, BEAT), sung("sa", 2 * BEAT, 2 * BEAT), sung("can", BAR, BEAT), sung("ción", BAR + BEAT, BEAT)]);
    const { told, findings } = await checkLyricStress(project, asked({ language: "es", words: "casa, canción" }), chainOf([fakeEnglish, spanishRules]));
    expect(findings.map(({ about, what }) => [about, what])).toEqual([
      ["casa", "said CA-sa, sung ca-SA"],
      ["canción", "said can-CIÓN, sung CAN-ción"],
    ]);
    expect(told).not.toContain("Unknown");
  });

  it("checks only the bars asked for", async () => {
    const project = withNotes([sung("the", 0, 2 * BEAT), sung("the", BAR, 2 * BEAT)]);
    const { findings } = await checkLyricStress(project, asked({ startBar: 2, endBar: 2 }), fakeEnglish);
    expect(findings.map((finding) => finding.bar)).toEqual([2]);
  });

  it("checks any track, even one not shown, and only that track's notes", async () => {
    const project = withNotes([sung("the", 0, 2 * BEAT), { ...sung("the", BAR, 2 * BEAT), trackId: 2 }]);
    expect((await checkLyricStress(project, asked(), fakeEnglish)).findings.map((finding) => finding.bar)).toEqual([1]);
    expect((await checkLyricStress(project, asked({ track: "Bass" }), fakeEnglish)).findings.map((finding) => finding.bar)).toEqual([2]);
  });

  it("is refused for a track that isn't there, and for Spanish without its words", async () => {
    const project = withNotes([sung("ca", 0, BEAT)]);
    await expect(checkLyricStress(project, asked({ track: "Choir" }), fakeEnglish)).rejects.toThrow("there is no track named Choir");
    await expect(checkLyricStress(project, asked({ language: "es" }), fakeEnglish)).rejects.toThrow("give the words as written");
  });

  it("says so when no notes are sung", async () => {
    expect((await checkLyricStress(withNotes([sung("", 0, BEAT)]), asked(), fakeEnglish)).told).toBe(`No sung syllables on Vocals, bars 1 to ${emptyProject.lengthBars}: put words on the notes first.`);
  });
});

describe("what Claude asks for", () => {
  it("is read with the whole track as 0 for both bars", () => {
    expect(stressCheckAsked({ track: "Vocals", start_bar: 0, end_bar: 0, language: "es", words: "" })).toEqual({ request: asked({ language: "es" }) });
  });

  it("is refused when a field is wrong", () => {
    const base = { track: "Vocals", start_bar: 1, end_bar: 4, language: "en", words: "" };
    expect(stressCheckAsked({ ...base, track: " " })).toHaveProperty("refusal");
    expect(stressCheckAsked({ ...base, start_bar: 0 })).toHaveProperty("refusal");
    expect(stressCheckAsked({ ...base, end_bar: 0 + 0.5 })).toHaveProperty("refusal");
    expect(stressCheckAsked({ ...base, start_bar: 5 })).toHaveProperty("refusal");
    expect(stressCheckAsked({ ...base, language: "fr" })).toHaveProperty("refusal");
    expect(stressCheckAsked({ ...base, words: null })).toHaveProperty("refusal");
  });
});
