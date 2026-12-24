import { describe, expect, it } from "vitest";
import type { NoteView } from "../bridge";
import {
  beatStrength,
  lyricStressCheck,
  MOST_FINDINGS_TOLD,
  MOST_RESULT_CHARACTERS,
  stressCheckTold,
  sungSyllables,
  wordsLinedUp,
  type Meter,
  type SungWord,
} from "./lyricStress";
import { known, UNKNOWN, type Stress, type StressAnswer } from "./wordStress/port";
import { NO_SPLITS, type Splits } from "./wordStress/splits";
import { YOUR_MARK } from "./wordStress/overrides";
import { NO_PLACES_MARKED, placesOn, type PlacesMarked } from "./wordStress/places";

const BEAT = 480;
const BAR = 4 * BEAT;
const FOUR_FOUR: Meter = { ticksPerBeat: BEAT, ticksPerBar: BAR, beatsPerBar: 4 };
const TRACK = 3;

let nextId = 1;
const sung = (lyric: string, startTick: number, durationTicks: number): NoteView => ({
  clipId: 1,
  noteId: nextId++,
  trackId: TRACK,
  pitch: 60,
  startTick,
  durationTicks,
  velocity: 100,
  lyric,
});

const P: Stress = "primary";
const U: Stress = "unstressed";

const FAKE = "a fake source";
const fakeAnswers = (words: Record<string, readonly Stress[]>): ReadonlyMap<string, StressAnswer> =>
  new Map(Object.entries(words).map(([word, stresses]) => [word, known(FAKE, stresses)]));

const FAKE_WORDS = fakeAnswers({ the: [U], singing: [P, U], sky: [P], above: [U, P], a: [U], love: [P], me: [U], tender: [P, U] });

function wordsOf(notes: readonly NoteView[], text: string): SungWord[] {
  const linedUp = wordsLinedUp(sungSyllables(notes), text, FOUR_FOUR);
  if ("mismatch" in linedUp) throw new Error(linedUp.mismatch);
  return linedUp.words;
}

const checked = (notes: readonly NoteView[], text: string, answers = FAKE_WORDS, splits: Splits = NO_SPLITS, places: PlacesMarked = NO_PLACES_MARKED) =>
  lyricStressCheck({ trackId: TRACK, words: wordsOf(notes, text), answers, splits, places, meter: FOUR_FOUR });

const markedAt = (note: NoteView, word: string, stresses: string, language = "en"): PlacesMarked =>
  placesOn([{ trackId: note.trackId, clipId: note.clipId, noteId: note.noteId, language, word, stresses }], TRACK, "en");

describe("a stress mark at one place", () => {
  const theTwice = () => [sung("the", 0, 2 * BEAT), sung("sky", 2 * BEAT, 2 * BEAT), sung("the", BAR, 2 * BEAT), sung("sky", BAR + 2 * BEAT, 2 * BEAT)];

  it("changes the findings at that place only", () => {
    const notes = theTwice();

    const { findings, here } = checked(notes, "the sky the sky", FAKE_WORDS, NO_SPLITS, markedAt(notes[2], "the", "1"));

    expect(findings.map(({ bar, about }) => [bar, about])).toEqual([[1, "the"]]);
    expect(here).toEqual([{ word: "the", where: "bar 2 beat 1" }]);
  });

  it("is told to Claude by where the word starts and on which track, as a place is named back", () => {
    const notes = theTwice();
    const check = checked(notes, "the sky the sky", FAKE_WORDS, NO_SPLITS, markedAt(notes[2], "the", "1"));

    expect(stressCheckTold(check, "on Vocals", "Vocals")).toContain('which wins there over their mark for the whole song: "the" at bar 2 beat 1 on Vocals.');
  });

  it("beats the word's mark, which beats the dictionary", () => {
    const notes = theTwice();
    const markedStrong = new Map([...FAKE_WORDS, ["the", known(YOUR_MARK, [P])]]);

    const byTheWordsMark = checked(notes, "the sky the sky", markedStrong);
    const byThePlace = checked(notes, "the sky the sky", markedStrong, NO_SPLITS, markedAt(notes[0], "the", "0"));

    expect(checked(notes, "the sky the sky").findings.map(({ bar }) => bar)).toEqual([1, 2]);
    expect(byTheWordsMark.findings).toEqual([]);
    expect(byThePlace.findings.map(({ bar }) => bar)).toEqual([1]);
    expect(byThePlace.yours).toEqual(["the"]);
  });

  it("counts a one-syllable word marked strong there, which a weak word on a strong beat no longer is", () => {
    const aBar = (at: number) => [sung("the", at, BEAT / 2), sung("sky", at + BEAT, BEAT), sung("for", at + 2 * BEAT, 2 * BEAT)];
    const notes = [...aBar(0), ...aBar(BAR)];
    const withFor = new Map([...FAKE_WORDS, ["for", known(FAKE, [U])]]);
    const found = (places: PlacesMarked) => checked(notes, "the sky for the sky for", withFor, NO_SPLITS, places).findings.map(({ bar, beat, about }) => [bar, beat, about]);

    expect(found(NO_PLACES_MARKED)).toEqual([
      [1, 3, "for"],
      [2, 3, "for"],
    ]);
    expect(found(markedAt(notes[2], "for", "1"))).toEqual([[2, 3, "for"]]);
  });

  it("holds only for the word it was made on and in its language", () => {
    const notes = theTwice();

    expect(checked(notes, "the sky the sky", FAKE_WORDS, NO_SPLITS, markedAt(notes[0], "a", "1")).findings).toHaveLength(2);
    expect(checked(notes, "the sky the sky", FAKE_WORDS, NO_SPLITS, placesOn([{ ...notes[0], language: "es", word: "the", stresses: "1" }], TRACK, "en")).findings).toHaveLength(2);
    expect(checked(notes, "the sky the sky", FAKE_WORDS, NO_SPLITS, placesOn([{ ...notes[0], trackId: TRACK + 1, language: "en", word: "the", stresses: "1" }], TRACK, "en")).findings).toHaveLength(2);
  });
});

describe("the lyric stress checker", () => {
  it('flags "the" on beat 1 held a half note', () => {
    const { findings } = checked([sung("the", 0, 2 * BEAT), sung("sky", 2 * BEAT, 2 * BEAT)], "the sky");
    expect(findings).toHaveLength(1);
    expect(findings[0]).toMatchObject({ bar: 1, beat: 1, about: "the", what: "weak word on the bar's first beat, held 2 beats, outweighing the stressed syllables beside it" });
  });

  it('does not flag "SING-ing" with SING on beat 1', () => {
    expect(checked([sung("sing", BAR, BEAT), sung("ing", BAR + BEAT, BEAT)], "singing").findings).toEqual([]);
  });

  it('flags "sing-ING" with ING on beat 1 and SING before it, off the beat', () => {
    const { findings } = checked([sung("sing", BAR - BEAT / 2, BEAT / 2), sung("ing", BAR, 2 * BEAT)], "singing");
    expect(findings).toHaveLength(1);
    expect(findings[0]).toMatchObject({ bar: 2, beat: 1, about: "singing", what: "said SING-ing, sung sing-ING" });
    expect(findings[0].notes).toHaveLength(2);
  });

  it("does not flag a weak syllable on a strong beat when the stressed ones beside it are heavier, as in even half notes", () => {
    const loveMeTender = [sung("love", 0, 2 * BEAT), sung("me", 2 * BEAT, 2 * BEAT), sung("ten", BAR, 2 * BEAT), sung("der", BAR + 2 * BEAT, 2 * BEAT)];
    expect(checked(loveMeTender, "love me tender").findings).toEqual([]);
  });

  it("does not flag a weak word on the middle of the bar held no longer than the stressed words beside it, as in plain quarter notes", () => {
    const answers = fakeAnswers({ want: [P], to: [U], hold: [P] });
    expect(checked([sung("want", BEAT, BEAT), sung("to", 2 * BEAT, BEAT), sung("hold", 3 * BEAT, BEAT)], "want to hold", answers).findings).toEqual([]);
    expect(checked([sung("want", BEAT, BEAT), sung("to", 2 * BEAT, 2 * BEAT), sung("hold", 4 * BEAT, BEAT / 2)], "want to hold", answers).findings).toHaveLength(1);
  });

  it("knows nothing of CMUdict: every stress comes from the source behind the port", () => {
    const flipped = fakeAnswers({ the: [P], sky: [U] });
    const { findings } = checked([sung("the", BEAT, BEAT), sung("sky", 2 * BEAT, 2 * BEAT)], "the sky", flipped);
    expect(findings).toEqual([expect.objectContaining({ about: "sky", what: expect.stringContaining("weak word on beat 3, a strong beat, held 2 beats") })]);
  });

  it("reports words the sources don't know as unknown, and judges none of them", () => {
    const answers = new Map<string, StressAnswer>([...FAKE_WORDS, ["glorp", UNKNOWN]]);
    const check = checked([sung("glorp", 0, 2 * BEAT), sung("glorp", BAR, 2 * BEAT)], "glorp glorp", answers);
    expect(check.unknown).toEqual(["glorp"]);
    expect(check.findings).toEqual([]);
    expect(stressCheckTold(check, "on Vocals", "Vocals")).toContain("Unknown words, not judged: glorp.");
  });

  it("holds a syllable on over the notes marked as held", () => {
    const [syllable] = sungSyllables([sung("the", 0, BEAT), sung("-", BEAT, BEAT)]);
    expect(syllable).toMatchObject({ text: "the", heldTicks: 2 * BEAT });
    expect(checked([sung("the", 0, BEAT), sung("-", BEAT, BEAT), sung("sky", 2 * BEAT, BEAT)], "the sky").findings).toHaveLength(1);
  });

  it("does not judge a word sung on more notes than it has syllables, nor a note singing several words", () => {
    const check = checked([sung("sk", 0, BEAT), sung("y", BEAT, BEAT)], "sky");
    expect(check.notLinedUp).toEqual(["sky (1 syllables on 2 notes)"]);
    expect(checked([sung("in the", 0, 2 * BEAT)], "in the").shared).toBe(1);
  });
});

describe("a word's typed syllables", () => {
  const tomorrow = fakeAnswers({ tomorrow: [U, P, U] });
  const sungOnTwoNotes = () => [sung("to", BAR - BEAT, BEAT), sung("morrow", BAR, 2 * BEAT)];
  const typed = (syllables: string[]): Splits => new Map([["tomorrow", syllables]]);

  it("are used by the check in place of the note count: three typed syllables on two notes are not judged", () => {
    const check = checked(sungOnTwoNotes(), "tomorrow", fakeAnswers({ tomorrow: [U, P] }), typed(["to", "mor", "row"]));
    expect(check.splitNotSung).toEqual(['"tomorrow" typed to-mor-row, 3 syllables, but sung on 2 notes (to-morrow)']);
    expect(check.notLinedUp).toEqual([]);
    expect(check.findings).toEqual([]);
  });

  it("judge a word whose syllables match the split, and not one whose stresses don't fit the split", () => {
    const threeNotes = [sung("to", BEAT, BEAT), sung("mor", 2 * BEAT, BEAT), sung("row", BAR, 2 * BEAT)];
    expect(checked(threeNotes, "tomorrow", tomorrow, typed(["to", "mor", "row"])).findings).toHaveLength(1);
    const notFitting = checked(threeNotes, "tomorrow", fakeAnswers({ tomorrow: [P, U] }), typed(["to", "mor", "row"]));
    expect(notFitting.notLinedUp).toEqual(["tomorrow (2 syllables known, typed to-mor-row)"]);
  });

  it("switched back to the notes, the word has as many syllables as notes again", () => {
    const typedThenBack = checked(sungOnTwoNotes(), "tomorrow", tomorrow, NO_SPLITS);
    expect(typedThenBack.splitNotSung).toEqual([]);
    expect(typedThenBack.notLinedUp).toEqual(["tomorrow (3 syllables on 2 notes)"]);
    expect(checked(sungOnTwoNotes(), "tomorrow", fakeAnswers({ tomorrow: [P, U] })).findings).toHaveLength(1);
  });

  it("whose count differs from the user's own mark say so, naming the mark", () => {
    const marked = new Map<string, StressAnswer>([["tomorrow", known(YOUR_MARK, [U, P, U])]]);
    const check = checked(sungOnTwoNotes(), "tomorrow", marked, typed(["tomor", "row"]));
    expect(check.notLinedUp).toEqual(["tomorrow (your mark has 3 syllables, typed tomor-row)"]);
  });

  it("of one syllable keep a word of more syllables in the dictionary from being judged on its one note", () => {
    const fire = fakeAnswers({ fire: [P, U] });
    expect(checked([sung("fire", 0, BEAT)], "fire", fire).notLinedUp).toEqual([]);
    expect(checked([sung("fire", 0, BEAT)], "fire", fire, new Map([["fire", ["fire"]]])).notLinedUp).toEqual(["fire (2 syllables known, typed fire)"]);
  });

  it("that don't match the notes are told plainly", () => {
    const check = checked(sungOnTwoNotes(), "tomorrow", tomorrow, typed(["to", "mor", "row"]));
    expect(stressCheckTold(check, "on Vocals", "Vocals")).toContain(
      'Typed syllables that don\'t match the notes they are sung on, not judged: "tomorrow" typed to-mor-row, 3 syllables, but sung on 2 notes (to-morrow).',
    );
  });
});

describe("words on notes", () => {
  it("are lined up with the words as written", () => {
    const syllables = sungSyllables([sung("ca", 0, BEAT), sung("sa", BEAT, BEAT), sung("can", 2 * BEAT, BEAT), sung("ción", 3 * BEAT, BEAT)]);
    const linedUp = wordsLinedUp(syllables, "¡Casa, canción!", FOUR_FOUR);
    expect("words" in linedUp && linedUp.words.map((word) => [word.key, word.syllables.length])).toEqual([["casa", 2], ["canción", 2]]);
    const shared = sungSyllables([sung("in the", 0, BEAT), sung("sky", BEAT, BEAT)]);
    expect("words" in wordsLinedUp(shared, "in the sky", FOUR_FOUR)).toBe(true);
  });

  it("are refused when they don't match the syllables sung", () => {
    const syllables = sungSyllables([sung("ca", 0, BEAT), sung("sa", BEAT, BEAT), sung("can", 2 * BEAT, BEAT), sung("ción", 3 * BEAT, BEAT)]);
    expect(wordsLinedUp(syllables, "casa cantar", FOUR_FOUR)).toEqual({ mismatch: 'the word "cantar" does not match the syllables sung from bar 1 beat 3 ("can")' });
    expect(wordsLinedUp(syllables, "casa", FOUR_FOUR)).toEqual({ mismatch: 'the words ran out before the syllable "can" at bar 1 beat 3' });
  });
});

describe("a beat's strength", () => {
  it("is greatest on a bar's first beat, then the middle of an even bar, then the other beats, then between them", () => {
    expect([0, 2 * BEAT, BEAT, BEAT / 2].map((tick) => beatStrength(tick, FOUR_FOUR))).toEqual([3, 2, 1, 0]);
    expect(beatStrength(BEAT + BEAT / 2, { ticksPerBeat: BEAT, ticksPerBar: 3 * BEAT, beatsPerBar: 3 })).toBe(0);
  });
});

describe("the checker's answer to Claude", () => {
  it(`stays under ${MOST_RESULT_CHARACTERS} characters (about 1,200 tokens) for a 32-bar verse that is all mismatches`, () => {
    const notes = Array.from({ length: 32 * 4 }, (_, beat) => sung(beat % 2 === 0 ? "the" : beat % 4 === 1 ? "sky" : "glorp" + beat, beat * BEAT, BEAT));
    const text = notes.map((note) => note.lyric).join(" ");
    const answers = new Map<string, StressAnswer>([...FAKE_WORDS, ...notes.filter((note) => note.lyric.startsWith("glorp")).map((note) => [note.lyric, UNKNOWN] as const)]);
    const check = checked(notes, text, answers);
    expect(check.findings.length).toBeGreaterThan(MOST_FINDINGS_TOLD);
    const told = stressCheckTold(check, "on Vocals, bars 1 to 32", "Vocals");
    expect(told).toContain(`and ${check.findings.length - MOST_FINDINGS_TOLD} more`);
    expect(told.length).toBeLessThan(MOST_RESULT_CHARACTERS);
  });
});
