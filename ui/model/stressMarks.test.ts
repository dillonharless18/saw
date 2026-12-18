import { describe, expect, it } from "vitest";
import type { NoteView, ProjectView } from "../bridge";
import { emptyProject, track } from "../testing/fakeBridge";
import { WHOLE_TRACK } from "./barRange";
import { checkLyricStress, type StressCheckAsked } from "./lyricStressRun";
import { isJudgedWith, keptCheck, markCycled, rechecked, stressMarksOf, type KeptStressCheck, type StressMark } from "./stressMarks";
import { YOUR_MARK } from "./wordStress/overrides";
import { askedOneByOne, known, UNKNOWN, type Stress, type StressBatch } from "./wordStress/port";

const BEAT = emptyProject.ticksPerBeat;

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

const withNotes = (notes: readonly NoteView[], stressOverrides = {}): ProjectView => ({
  ...emptyProject,
  tracks: [track(1, "Vocals")],
  trackId: 1,
  notes: [...notes],
  stressOverrides,
});

const asked = (words: string): StressCheckAsked => ({ track: "Vocals", startBar: WHOLE_TRACK, endBar: WHOLE_TRACK, language: "en", words });

const dictionary = (words: Record<string, Stress[]>): StressBatch =>
  askedOneByOne({ name: "fake", stressOf: async (word) => (words[word] ? known("fake", words[word]) : UNKNOWN) });

const DICTIONARY = dictionary({ the: ["unstressed"], desert: ["primary", "unstressed"] });

const desertSungDeSERT = () => withNotes([sung("the", BEAT / 2, BEAT / 2), sung("de", BEAT, BEAT), sung("sert", 2 * BEAT, 2 * BEAT)]);

async function checked(project: ProjectView, words: string, source: StressBatch = DICTIONARY): Promise<KeptStressCheck> {
  const ask = asked(words);
  return keptCheck(ask, await checkLyricStress(project, ask, source), project.stressOverrides);
}

const mark = (more: Partial<StressMark>): StressMark => ({
  language: "en",
  word: "desert",
  syllable: 0,
  syllablesSung: 2,
  stress: "primary",
  wordStresses: ["primary", "unstressed"],
  answered: true,
  yours: false,
  note: sung("de", 0, BEAT),
  ...more,
});

describe("a syllable's mark, clicked", () => {
  it("makes a weak syllable the strong one, and the word's strong one weak", () => {
    expect(markCycled(mark({ syllable: 1, stress: "unstressed" }))).toBe("01");
  });

  it("makes the strong syllable weak", () => {
    expect(markCycled(mark({ syllable: 0 }))).toBe("00");
  });

  it("keeps a secondary stress it was not clicked on, and makes a clicked secondary strong", () => {
    const threeSyllables = { syllablesSung: 3, wordStresses: ["primary", "unstressed", "secondary"] as Stress[] };
    expect(markCycled(mark({ ...threeSyllables, syllable: 1, stress: "unstressed" }))).toBe("012");
    expect(markCycled(mark({ ...threeSyllables, syllable: 2, stress: "secondary" }))).toBe("001");
  });

  it("gives a word the dictionary could not line up as many syllables as notes it is sung on", () => {
    expect(markCycled(mark({ syllablesSung: 2, wordStresses: null, stress: null, syllable: 1 }))).toBe("01");
  });
});

describe("the marks of a check", () => {
  it("marks every judged syllable with its stress, on its first note", async () => {
    const project = desertSungDeSERT();
    const marks = stressMarksOf(await checked(project, "the desert"));
    expect(marks.map(({ word, syllable, stress, yours }) => [word, syllable, stress, yours])).toEqual([
      ["the", 0, "unstressed", false],
      ["desert", 0, "primary", false],
      ["desert", 1, "unstressed", false],
    ]);
    expect(marks[2].note).toEqual(expect.objectContaining({ noteId: project.notes[2].noteId }));
  });

  it("marks an unknown word's syllables with no stress, ready to be set", async () => {
    const marks = stressMarksOf(await checked(withNotes([sung("glim", 0, BEAT), sung("mer", BEAT, BEAT)]), "glimmer"));
    expect(marks.map(({ stress, wordStresses, syllablesSung }) => [stress, wordStresses, syllablesSung])).toEqual([
      [null, null, 2],
      [null, null, 2],
    ]);
  });

  it("says which marks are the user's", async () => {
    const project = desertSungDeSERT();
    const marks = stressMarksOf(await checked(project, "the desert", dictionary({ desert: ["unstressed", "primary"] })));
    expect(marks.filter((each) => each.word === "desert").every((each) => !each.yours)).toBe(true);
    const yours = stressMarksOf((await rechecked(withNotes(project.notes, { en: { desert: "01" } }), await checked(project, "the desert"), DICTIONARY))!);
    expect(yours.filter((each) => each.word === "desert").map((each) => each.yours)).toEqual([true, true]);
  });

  it("leaves out a note that sings several words at once", async () => {
    const marks = stressMarksOf(await checked(withNotes([sung("the desert", 0, BEAT)]), "the desert"));
    expect(marks).toEqual([]);
  });
});

describe("a check run again after a mark", () => {
  it("judges the word as marked, so a mismatch the mark answers goes", async () => {
    const project = desertSungDeSERT();
    const before = await checked(project, "the desert");
    expect(before.findings.map((finding) => finding.about)).toEqual(["desert"]);

    const after = await rechecked(withNotes(project.notes, { en: { desert: "01" } }), before, DICTIONARY);

    expect(after?.findings).toEqual([]);
    expect(after?.answers.get("desert")).toEqual(known(YOUR_MARK, ["unstressed", "primary"]));
  });

  it("goes back to the dictionary once the mark is cleared", async () => {
    const project = desertSungDeSERT();
    const marked = await rechecked(withNotes(project.notes, { en: { desert: "01" } }), await checked(project, "the desert"), DICTIONARY);

    const cleared = await rechecked(project, marked!, DICTIONARY);

    expect(cleared?.findings.map((finding) => finding.about)).toEqual(["desert"]);
  });

  it("keeps the answers of the check it repeats, such as Claude's, without asking anyone again", async () => {
    const project = withNotes([sung("glim", 0, BEAT), sung("mer", BEAT, 2 * BEAT)]);
    const claudeKnew = await checked(project, "glimmer", dictionary({ glimmer: ["primary", "unstressed"] }));

    const again = await rechecked(project, claudeKnew, DICTIONARY);

    expect(again?.answers.get("glimmer")).toEqual(known("fake", ["primary", "unstressed"]));
  });

  it("brings back an earlier answer, such as Claude's, once a mark on that word is cleared", async () => {
    const project = withNotes([sung("glim", BEAT / 2, BEAT / 2), sung("mer", BEAT, 2 * BEAT)]);
    const claudeKnew = await checked(project, "glimmer", dictionary({ glimmer: ["primary", "unstressed"] }));
    expect(claudeKnew.findings.map((finding) => finding.about)).toEqual(["glimmer"]);
    const marked = await rechecked(withNotes(project.notes, { en: { glimmer: "01" } }), claudeKnew, DICTIONARY);
    expect(marked?.findings).toEqual([]);

    const cleared = await rechecked(project, marked!, DICTIONARY);

    expect(cleared?.answers.get("glimmer")).toEqual(known("fake", ["primary", "unstressed"]));
    expect(cleared?.findings.map((finding) => finding.about)).toEqual(["glimmer"]);
  });

  it("knows which marks it was judged with", async () => {
    const project = desertSungDeSERT();
    const before = await checked(project, "the desert");
    expect(isJudgedWith(before, {})).toBe(true);
    expect(isJudgedWith(before, { en: { desert: "01" } })).toBe(false);
    const after = await rechecked(withNotes(project.notes, { en: { desert: "01" } }), before, DICTIONARY);
    expect(isJudgedWith(after!, { en: { desert: "01" } })).toBe(true);
  });

  it("gives nothing when the words no longer line up with the notes", async () => {
    const project = desertSungDeSERT();
    const before = await checked(project, "the desert");
    expect(await rechecked(withNotes([sung("hey", 0, BEAT)]), before, DICTIONARY)).toBeNull();
  });
});
