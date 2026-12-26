import { describe, expect, it } from "vitest";
import type { NoteView, ProjectView } from "../bridge";
import { emptyProject, track } from "../testing/fakeBridge";
import { WHOLE_TRACK } from "./barRange";
import { checkLyricStress, stressCheckAsked, type StressCheckAsked } from "./lyricStressRun";
import { overridesOf } from "./wordStress/overrides";
import { askedOneByOne, chainOf, known, thenAskingTheRest, UNKNOWN, type StressBatch, type StressSource } from "./wordStress/port";
import { bundledCmudict } from "./wordStress/cmudictLoaded";
import { spanishRules } from "./wordStress/spanish";
import { cmudictEntries, cmudictSource } from "./wordStress/cmudict";
import { yourMarksThen } from "./stressMarks";
import { NO_WORD_MARKS, type WordMarks } from "./wordStress/wordsMarked";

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

const asked = (words: string, more: Partial<StressCheckAsked> = {}): StressCheckAsked => ({ track: "Vocals", startBar: WHOLE_TRACK, endBar: WHOLE_TRACK, language: "en", words, ...more });

const fakeEnglishWord: StressSource = {
  name: "fake English",
  stressOf: async (word, language) => {
    const words: Record<string, ReturnType<typeof known>["stresses"]> = { the: ["unstressed"], sky: ["primary"], singing: ["primary", "unstressed"] };
    return language === "en" && words[word] ? known("fake English", words[word]) : UNKNOWN;
  },
};
const fakeEnglish = askedOneByOne(fakeEnglishWord);

describe("checking a track's lyric stress", () => {
  it("lines the words up with the syllables on the notes and tells what it finds", async () => {
    const project = withNotes([sung("the", 0, 2 * BEAT), sung("sky", 2 * BEAT, 2 * BEAT), sung("sing", BAR, BEAT), sung("ing", BAR + BEAT, BEAT)]);
    const { told, findings } = await checkLyricStress(project, asked("the sky singing"), fakeEnglish);
    expect(told.split("\n")[0]).toBe(`Checked 3 sung words on Vocals, bars 1 to ${emptyProject.lengthBars}: 1 stress mismatch.`);
    expect(told).toContain(`bar 1 beat 1 "the": weak word on the bar's first beat, held 2 beats`);
    expect(findings).toEqual([expect.objectContaining({ trackId: 1, about: "the" })]);
  });

  it("checks a Spanish line by the Spanish spelling rules", async () => {
    const project = withNotes([sung("ca", BEAT, BEAT), sung("sa", 2 * BEAT, 2 * BEAT), sung("can", BAR, BEAT), sung("ción", BAR + BEAT, BEAT)]);
    const { told, findings } = await checkLyricStress(project, asked("casa, canción", { language: "es" }), askedOneByOne(chainOf([fakeEnglishWord, spanishRules])));
    expect(findings.map(({ about, what }) => [about, what])).toEqual([
      ["casa", "said CA-sa, sung ca-SA"],
      ["canción", "said can-CIÓN, sung CAN-ción"],
    ]);
    expect(told).not.toContain("Unknown");
  });

  it("judges a word the user marked by its mark, and says so", async () => {
    const project = withNotes([sung("the", 0, 2 * BEAT), sung("sky", 2 * BEAT, 2 * BEAT), sung("sing", BAR, BEAT), sung("ing", BAR + BEAT, BEAT)]);
    const { told, findings } = await checkLyricStress(project, asked("the sky singing"), thenAskingTheRest(overridesOf({ en: { the: "1" } }), fakeEnglish));
    expect(findings).toEqual([]);
    expect(told).toContain("Stressed as the user marked them by hand, which wins over any dictionary: the.");
  });

  it("checks only the bars asked for", async () => {
    const project = withNotes([sung("the", 0, 2 * BEAT), sung("sky", 2 * BEAT, BEAT), sung("the", BAR, 2 * BEAT), sung("sky", BAR + 2 * BEAT, BEAT)]);
    const { findings } = await checkLyricStress(project, asked("the sky", { startBar: 2, endBar: 2 }), fakeEnglish);
    expect(findings.map((finding) => finding.bar)).toEqual([2]);
  });

  it("checks any track, even one not shown, and only that track's notes", async () => {
    const onBass = (note: NoteView): NoteView => ({ ...note, trackId: 2 });
    const project = withNotes([sung("the", 0, 2 * BEAT), sung("sky", 2 * BEAT, BEAT), onBass(sung("the", BAR, 2 * BEAT)), onBass(sung("sky", BAR + 2 * BEAT, BEAT))]);
    expect((await checkLyricStress(project, asked("the sky"), fakeEnglish)).findings.map((finding) => finding.bar)).toEqual([1]);
    expect((await checkLyricStress(project, asked("the sky", { track: "Bass" }), fakeEnglish)).findings.map((finding) => finding.bar)).toEqual([2]);
  });

  it("is refused for a track that isn't there, and for words that don't match the notes", async () => {
    const project = withNotes([sung("ca", 0, BEAT)]);
    await expect(checkLyricStress(project, asked("ca", { track: "Choir" }), fakeEnglish)).rejects.toThrow("there is no track named Choir");
    await expect(checkLyricStress(project, asked("casa", { language: "es" }), fakeEnglish)).rejects.toThrow("Give the words exactly as they are sung");
  });

  it("says so when no notes are sung", async () => {
    expect((await checkLyricStress(withNotes([sung("", 0, BEAT)]), asked("la"), fakeEnglish)).told).toBe(`No sung syllables on Vocals, bars 1 to ${emptyProject.lengthBars}: put words on the notes first.`);
  });
});

describe("a word clipped with an apostrophe", () => {
  const claudeAsked: string[][] = [];
  const claude: StressBatch = {
    name: "Claude",
    async stressesOf(words) {
      claudeAsked.push([...words]);
      return new Map(words.map((word) => [word, UNKNOWN]));
    },
  };
  const fromTheDictionary = thenAskingTheRest(askedOneByOne(bundledCmudict), claude);

  it("is judged from the bundled dictionary as the word it is, with nothing left for Claude", async () => {
    claudeAsked.length = 0;
    const project = withNotes([sung("co", 0, BEAT), sung("min’", BEAT, BEAT), sung("'cause", BAR, 2 * BEAT), sung("go", BAR + 2 * BEAT, BEAT), sung("in'", BAR + 3 * BEAT, BEAT), sung("'em", 2 * BAR, BEAT)]);
    const { told, findings } = await checkLyricStress(project, asked("comin’ 'cause goin' 'em"), fromTheDictionary);
    expect(claudeAsked).toEqual([]);
    expect(told).not.toMatch(/Unknown|syllables on/);
    expect(findings.map(({ about, what }) => [about, what.split(",")[0]])).toEqual([["'cause", "weak word on the bar's first beat"]]);
  });

  it("lines up with syllables sung with or without the apostrophe", async () => {
    claudeAsked.length = 0;
    const project = withNotes([sung("co", 0, BEAT), sung("min", BEAT, BEAT), sung("co", 2 * BEAT, BEAT), sung("min'", 3 * BEAT, BEAT)]);
    const { findings } = await checkLyricStress(project, asked("comin' comin"), fromTheDictionary);
    expect(findings).toEqual([]);
    expect(claudeAsked).toEqual([["comin"]]);
  });
});

describe("what Claude asks for", () => {
  it("is read with the whole track as 0 for both bars", () => {
    expect(stressCheckAsked({ track: "Vocals", start_bar: 0, end_bar: 0, language: "es", words: "la casa" })).toEqual({ request: asked("la casa", { language: "es" }) });
  });

  it("is refused when a field is wrong", () => {
    const base = { track: "Vocals", start_bar: 1, end_bar: 4, language: "en", words: "the sky" };
    expect(stressCheckAsked({ ...base, track: " " })).toHaveProperty("refusal");
    expect(stressCheckAsked({ ...base, start_bar: 0 })).toHaveProperty("refusal");
    expect(stressCheckAsked({ ...base, end_bar: 0 + 0.5 })).toHaveProperty("refusal");
    expect(stressCheckAsked({ ...base, start_bar: 5 })).toHaveProperty("refusal");
    expect(stressCheckAsked({ ...base, language: "fr" })).toHaveProperty("refusal");
    expect(stressCheckAsked({ ...base, words: null })).toHaveProperty("refusal");
    expect(stressCheckAsked({ ...base, words: " " })).toHaveProperty("refusal");
  });
});

const A_FEW_WAYS = cmudictSource(async () =>
  cmudictEntries(
    [
      "record R AH0 K AO1 R D",
      "record(2) R EH1 K ER0 D",
      "record(3) R IH0 K AO1 R D",
      "every EH1 V ER0 IY0",
      "every(2) EH1 V R IY0",
      "fire F AY1 ER0",
      "fire(2) F AY1 R",
      "the DH AH0",
      "the(2) DH AH1",
      "my M AY1",
    ].join("\n"),
  ),
);

const RECORD_NOUN = "R EH1 K ER0 D";

const recSungStrongWeak = () => withNotes([sung("my", 0, BEAT), sung("rec", BAR, 2 * BEAT), sung("ord", BAR + 2 * BEAT, BEAT)]);

const checkedWith = (project: ProjectView, words: string, marks: Partial<WordMarks> = {}) =>
  checkLyricStress(project, asked(words), yourMarksThen({ ...NO_WORD_MARKS, ...marks }, askedOneByOne(A_FEW_WAYS)));

describe("a word said more than one way", () => {
  it("is judged by its first way when none is chosen, and the result names its ways in one line", async () => {
    const { told, findings } = await checkedWith(recSungStrongWeak(), "my record");
    expect(findings.map(({ about, what }) => [about, what])).toEqual([["record", "said rec-ORD, sung REC-ord"]]);
    expect(told).toContain('Said more than one way, none chosen, judged by the first: "record" 1 ruh-KORD, 2 REK-erd, 3 ri-KORD.');
  });

  it("is judged by the way the user chose, and the result says so", async () => {
    const { told, findings } = await checkedWith(recSungStrongWeak(), "my record", { wordWays: { en: { record: RECORD_NOUN } } });
    expect(findings).toEqual([]);
    expect(told).toContain('Said the way the user chose: "record" REK-erd.');
    expect(told).not.toContain("none chosen");
  });

  it("is judged by the user's stress mark over a chosen way", async () => {
    const { told, findings } = await checkedWith(recSungStrongWeak(), "my record", { wordWays: { en: { record: RECORD_NOUN } }, stressOverrides: { en: { record: "01" } } });
    expect(findings.map(({ about }) => about)).toEqual(["record"]);
    expect(told).toContain("Stressed as the user marked them by hand, which wins over any dictionary: record.");
    expect(told).not.toContain("Said the way the user chose");
  });

  it("is named only where another way would be judged differently on these notes", async () => {
    const project = withNotes([sung("the", 0, BEAT), sung("fire", BEAT, BEAT), sung("ev", BAR, BEAT), sung("er", BAR + BEAT, BEAT), sung("y", BAR + 2 * BEAT, BEAT)]);
    const { told } = await checkedWith(project, "the fire every");
    expect(told).not.toContain("Said more than one way");
  });

  it("is named when its first way doesn't fit the notes and another would", async () => {
    const project = withNotes([sung("ev", BAR, 2 * BEAT), sung("ery", BAR + 2 * BEAT, BEAT)]);
    const { told } = await checkedWith(project, "every");
    expect(told).toContain('Said more than one way, none chosen, judged by the first: "every" 1 EV-er-ee, 2 EV-ree.');
  });
});
