import { describe, expect, it } from "vitest";
import type { NoteView, PlaceMark, ProjectView } from "../bridge";
import { emptyProject, track } from "../testing/fakeBridge";
import { WHOLE_TRACK } from "./barRange";
import { checkLyricStress, type StressCheckAsked } from "./lyricStressRun";
import { beneathYourMarks, isJudgedWith, keptCheck, markCycled, markCycledHere, rechecked, stressMarksOf, wholeSongMarkSet, yourMarksThen, type KeptStressCheck, type StressMark } from "./stressMarks";
import { digitsListed, SHARED_LIST, songsOwn } from "./wordStress/listed";
import { overridesOf, YOUR_MARK } from "./wordStress/overrides";
import { cmudictEntries, cmudictSource } from "./wordStress/cmudict";
import { askedOneByOne, isKnown, known, stressesOfDigits, thenAskingTheRest, UNKNOWN, type Stress, type StressBatch } from "./wordStress/port";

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

const withNotes = (notes: readonly NoteView[], stressOverrides = {}, syllableSplits = {}): ProjectView => ({
  ...emptyProject,
  tracks: [track(1, "Vocals")],
  trackId: 1,
  notes: [...notes],
  stressOverrides,
  syllableSplits,
});

const marksOnly = (stressOverrides = {}, syllableSplits = {}, wordWays = {}, placeStresses: readonly PlaceMark[] = []) => ({ stressOverrides, syllableSplits, wordWays, placeStresses });

const asked = (words: string): StressCheckAsked => ({ track: "Vocals", startBar: WHOLE_TRACK, endBar: WHOLE_TRACK, language: "en", words });

const dictionary = (words: Record<string, Stress[]>): StressBatch =>
  askedOneByOne({ name: "fake", stressOf: async (word) => (words[word] ? known("fake", words[word]) : UNKNOWN) });

const overridesFirst = (project: ProjectView) => thenAskingTheRest(overridesOf(project.stressOverrides), DICTIONARY);

const DICTIONARY = dictionary({ the: ["unstressed"], desert: ["primary", "unstressed"] });

const desertSungDeSERT = () => withNotes([sung("the", BEAT / 2, BEAT / 2), sung("de", BEAT, BEAT), sung("sert", 2 * BEAT, 2 * BEAT)]);

async function checked(project: ProjectView, words: string, source: StressBatch = DICTIONARY): Promise<KeptStressCheck> {
  const ask = asked(words);
  return keptCheck(ask, await checkLyricStress(project, ask, source), project);
}

const mark = (more: Partial<StressMark>): StressMark => ({
  place: { trackId: 1, clipId: 1, noteId: 1 },
  language: "en",
  word: "desert",
  syllable: 0,
  syllablesSung: 2,
  stress: "primary",
  wordStresses: ["primary", "unstressed"],
  wholeSongStresses: ["primary", "unstressed"],
  answered: true,
  yours: false,
  here: false,
  splitNotSung: null,
  note: sung("de", 0, BEAT),
  ...more,
});

const stressesOf = (digits: string): readonly Stress[] => {
  const answer = stressesOfDigits("clicked", digits);
  return isKnown(answer) ? answer.stresses : [];
};

const clickedOn = (word: StressMark, times: number): string[] =>
  Array.from({ length: times }).reduce<string[]>((steps) => {
    const before = steps.at(-1);
    return [...steps, markCycled({ ...word, wholeSongStresses: before === undefined ? word.wholeSongStresses : stressesOf(before) })];
  }, []);

describe("a syllable's mark, clicked", () => {
  it("steps the strong syllable to a bit hard, then weak, then strong again", () => {
    expect(clickedOn(mark({ syllable: 0 }), 3)).toEqual(["20", "00", "10"]);
  });

  it("steps a weak syllable to strong, then a bit hard, then weak again, and the word's strong one goes weak", () => {
    expect(clickedOn(mark({ syllable: 1, stress: "unstressed" }), 3)).toEqual(["01", "02", "00"]);
  });

  it("keeps a middle stress it was not clicked on, and makes a clicked middle stress weak", () => {
    const threeSyllables = { syllablesSung: 3, wholeSongStresses: ["primary", "unstressed", "secondary"] as Stress[] };
    expect(markCycled(mark({ ...threeSyllables, syllable: 1, stress: "unstressed" }))).toBe("012");
    expect(markCycled(mark({ ...threeSyllables, syllable: 2, stress: "secondary" }))).toBe("100");
  });

  it("gives a word the dictionary could not line up as many syllables as notes it is sung on", () => {
    expect(markCycled(mark({ syllablesSung: 2, wholeSongStresses: null, stress: null, syllable: 1 }))).toBe("01");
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

describe("a click on a word clipped with an apostrophe", () => {
  const cominSung = (stressOverrides = {}) => withNotes([sung("co", 0, BEAT), sung("min'", BEAT, BEAT)], stressOverrides);
  const clicked = async (project: ProjectView, syllable: number) =>
    wholeSongMarkSet(stressMarksOf(await checked(project, "comin'", overridesFirst(project)))[syllable], project.stressOverrides);

  it("changes the bare word's mark when that is the one it is judged by, so the word keeps one mark", async () => {
    expect(await clicked(cominSung({ en: { comin: "10" } }), 1)).toEqual({ word: "comin", stresses: "01" });
  });

  it("saves under the word itself when it has its own mark, or none", async () => {
    expect(await clicked(cominSung({ en: { "comin'": "01" } }), 0)).toEqual({ word: "comin'", stresses: "10" });
    expect(await clicked(cominSung(), 0)).toEqual({ word: "comin'", stresses: "10" });
  });

  it("changes the word's own mark, the one in force, when the bare word has one too", async () => {
    expect(await clicked(cominSung({ en: { comin: "10", "comin'": "01" } }), 1)).toEqual({ word: "comin'", stresses: "02" });
  });

  it("is judged by the dictionary again once that one mark is cleared", async () => {
    const project = cominSung({ en: { comin: "10" } });
    const { word } = await clicked(project, 1);
    const cleared = cominSung({ en: Object.fromEntries(Object.entries({ comin: "10" }).filter(([key]) => key !== word)) });

    expect(stressMarksOf(await checked(cleared, "comin'", overridesFirst(cleared))).map(({ yours }) => yours)).toEqual([false, false]);
  });
});

describe("a mark at one place, on the roll", () => {
  const desertTwice = () =>
    withNotes([sung("de", 0, BEAT), sung("sert", BEAT, BEAT), sung("de", 4 * BEAT, BEAT), sung("sert", 5 * BEAT, BEAT)], { en: { desert: "10" } });
  const markedAtTheSecond = (project: ProjectView, stresses: string): ProjectView => ({
    ...project,
    placeStresses: [{ trackId: 1, clipId: 1, noteId: project.notes[2].noteId, language: "en", word: "desert", stresses }],
  });

  it("shows the place's stresses where it is, framed as here, and the word's mark everywhere else", async () => {
    const project = markedAtTheSecond(desertTwice(), "01");
    const marks = stressMarksOf(await checked(project, "desert desert", overridesFirst(project)));

    expect(marks.map(({ stress, yours, here }) => [stress, yours, here])).toEqual([
      ["primary", true, false],
      ["unstressed", true, false],
      ["unstressed", true, true],
      ["primary", true, true],
    ]);
    expect(marks[3].place).toEqual({ trackId: 1, clipId: 1, noteId: project.notes[2].noteId });
    expect(marks[3].wholeSongStresses).toEqual(["primary", "unstressed"]);
  });

  it("steps the place's own stress on an option-click, and the word's for the whole song on a plain click", async () => {
    const project = markedAtTheSecond(desertTwice(), "01");
    const second = stressMarksOf(await checked(project, "desert desert", overridesFirst(project)))[2];

    expect(markCycledHere(second)).toBe("10");
    expect(markCycled(second)).toBe("20");
  });

  it("is judged again when a place mark changes", async () => {
    const project = desertTwice();
    const before = await checked(project, "desert desert", overridesFirst(project));

    expect(isJudgedWith(before, project)).toBe(true);
    expect(isJudgedWith(before, markedAtTheSecond(project, "01"))).toBe(false);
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

  it("goes to the word stress list ahead of the dictionary once a mark set before the first check is cleared", async () => {
    const project = desertSungDeSERT();
    const markedProject = withNotes(project.notes, { en: { desert: "10" } });
    const beneath = beneathYourMarks(digitsListed(SHARED_LIST, async () => ({ desert: "01" })), DICTIONARY, songsOwn({}));
    const marked = await checked(markedProject, "the desert", yourMarksThen(markedProject, beneath));
    expect(marked.answers.get("desert")).toEqual(known(YOUR_MARK, ["primary", "unstressed"]));

    const cleared = await rechecked(project, marked, beneath);

    expect(cleared?.answers.get("desert")).toEqual(known(SHARED_LIST, ["unstressed", "primary"]));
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

  it("judges a word again by the way the user chose, and by the dictionary's first once the choice is forgotten", async () => {
    const record = askedOneByOne(cmudictSource(async () => cmudictEntries("record R AH0 K AO1 R D\nrecord(2) R EH1 K ER0 D")));
    const project = withNotes([sung("rec", 0, 2 * BEAT), sung("ord", 2 * BEAT, BEAT)]);
    const first = await checked(project, "record", record);
    expect(first.findings.map((finding) => finding.about)).toEqual(["record"]);

    const chosen = await rechecked({ ...project, wordWays: { en: { record: "R EH1 K ER0 D" } } }, first, record);
    expect(chosen?.findings).toEqual([]);
    expect(chosen?.beneath.get("record")).toMatchObject(known("CMUdict", ["unstressed", "primary"]));

    const forgotten = await rechecked(project, chosen!, record);
    expect(forgotten?.findings.map((finding) => finding.about)).toEqual(["record"]);
  });

  it("knows which marks it was judged with", async () => {
    const project = desertSungDeSERT();
    const before = await checked(project, "the desert");
    expect(isJudgedWith(before, marksOnly())).toBe(true);
    expect(isJudgedWith(before, marksOnly({ en: { desert: "01" } }))).toBe(false);
    expect(isJudgedWith(before, marksOnly({}, { en: { desert: "de-sert" } }))).toBe(false);
    expect(isJudgedWith(before, marksOnly({}, {}, { en: { desert: "D EH1 Z ER0 T" } }))).toBe(false);
    const after = await rechecked(withNotes(project.notes, { en: { desert: "01" } }), before, DICTIONARY);
    expect(isJudgedWith(after!, marksOnly({ en: { desert: "01" } }))).toBe(true);
  });

  it("gives nothing when the words no longer line up with the notes", async () => {
    const project = desertSungDeSERT();
    const before = await checked(project, "the desert");
    expect(await rechecked(withNotes([sung("hey", 0, BEAT)]), before, DICTIONARY)).toBeNull();
  });
});

describe("a middle mark", () => {
  const findingsOf = async (project: ProjectView, source: StressBatch) =>
    (await checked(project, "the desert", thenAskingTheRest(overridesOf(project.stressOverrides), source))).findings.map(({ about, what, why }) => [about, what, why]);

  it("is judged like the dictionaries' secondary stress", async () => {
    const dictionarySaysSecondary = await findingsOf(desertSungDeSERT(), dictionary({ the: ["unstressed"], desert: ["primary", "secondary"] }));
    const markedABitHard = await findingsOf(withNotes(desertSungDeSERT().notes, { en: { desert: "12" } }), DICTIONARY);
    const markedWeak = await findingsOf(withNotes(desertSungDeSERT().notes, { en: { desert: "10" } }), DICTIONARY);

    expect(markedABitHard).toEqual(dictionarySaysSecondary);
    expect(markedWeak).not.toEqual(dictionarySaysSecondary);
  });
});

describe("a check run again after a word's syllables are typed", () => {
  const sungOnTwoNotes = () => [sung("to", 0, BEAT), sung("morrow", BEAT, 2 * BEAT)];
  const TOMORROW = dictionary({ tomorrow: ["unstressed", "primary", "unstressed"] });

  it("follows the split, and goes back to the notes once it is removed", async () => {
    const before = await checked(withNotes(sungOnTwoNotes()), "tomorrow", TOMORROW);
    expect(stressMarksOf(before).every((each) => each.splitNotSung === null)).toBe(true);

    const typed = await rechecked(withNotes(sungOnTwoNotes(), {}, { en: { tomorrow: "to-mor-row" } }), before, TOMORROW);
    const back = await rechecked(withNotes(sungOnTwoNotes()), typed!, TOMORROW);

    expect(stressMarksOf(typed!).map((each) => [each.stress, each.splitNotSung])).toEqual([
      [null, ["to", "mor", "row"]],
      [null, ["to", "mor", "row"]],
    ]);
    expect(stressMarksOf(back!).every((each) => each.splitNotSung === null)).toBe(true);
  });

  it("judges a mark's stresses against the split when the split matches the notes", async () => {
    const project = withNotes(sungOnTwoNotes(), { en: { tomorrow: "01" } }, { en: { tomorrow: "tom-orrow" } });
    const marks = stressMarksOf(await checked(project, "tomorrow", overridesFirst(project)));
    expect(marks.map((each) => [each.stress, each.yours, each.splitNotSung])).toEqual([
      ["unstressed", true, null],
      ["primary", true, null],
    ]);
  });
});

