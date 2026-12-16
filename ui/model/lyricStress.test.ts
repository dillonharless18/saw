import { describe, expect, it } from "vitest";
import type { NoteView } from "../bridge";
import {
  beatStrength,
  candidateWords,
  lyricStressCheck,
  MOST_FINDINGS_TOLD,
  MOST_RESULT_CHARACTERS,
  stressCheckTold,
  sungSyllables,
  wordsJoined,
  wordsLinedUp,
  type Meter,
  type SungWord,
} from "./lyricStress";
import { known, UNKNOWN, type Stress, type StressAnswer } from "./wordStress/port";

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

const FAKE_WORDS = fakeAnswers({ the: [U], singing: [P, U], sky: [P], above: [U, P], a: [U] });
const isFakeWord = (key: string) => FAKE_WORDS.has(key);

function checked(notes: readonly NoteView[], answers = FAKE_WORDS) {
  const words = wordsJoined(sungSyllables(notes), (key) => answers.has(key));
  return lyricStressCheck({ trackId: TRACK, words, answers, meter: FOUR_FOUR });
}

describe("the lyric stress checker", () => {
  it('flags "the" on beat 1 held a half note', () => {
    const { findings } = checked([sung("the", 0, 2 * BEAT), sung("sky", 2 * BEAT, 2 * BEAT)]);
    expect(findings).toHaveLength(1);
    expect(findings[0]).toMatchObject({ bar: 1, beat: 1, about: "the", what: "weak word on the bar's first beat, held 2 beats" });
  });

  it('does not flag "SING-ing" with SING on beat 1', () => {
    expect(checked([sung("sing", BAR, BEAT), sung("ing", BAR + BEAT, BEAT)]).findings).toEqual([]);
  });

  it('flags "sing-ING" with ING on beat 1 and SING before it, off the beat', () => {
    const { findings } = checked([sung("sing", BAR - BEAT / 2, BEAT / 2), sung("ing", BAR, 2 * BEAT)]);
    expect(findings).toHaveLength(1);
    expect(findings[0]).toMatchObject({ bar: 2, beat: 1, about: "singing", what: "said SING-ing, sung sing-ING" });
    expect(findings[0].notes).toHaveLength(2);
  });

  it("knows nothing of CMUdict: every stress comes from the source behind the port", () => {
    const flipped = fakeAnswers({ the: [P], sky: [U] });
    const { findings } = checked([sung("the", 0, 2 * BEAT), sung("sky", 2 * BEAT, 2 * BEAT)], flipped);
    expect(findings).toEqual([expect.objectContaining({ about: "sky", what: "weak word on beat 3, a strong beat, held 2 beats" })]);
  });

  it("reports words the sources don't know as unknown, and judges none of them", () => {
    const answers = new Map<string, StressAnswer>([...FAKE_WORDS, ["glorp", UNKNOWN]]);
    const check = checked([sung("glorp", 0, 2 * BEAT), sung("glorp", BAR, 2 * BEAT)], answers);
    expect(check.unknown).toEqual(["glorp"]);
    expect(check.findings).toEqual([]);
    expect(stressCheckTold(check, "on Vocals")).toContain("Unknown words, not judged: glorp.");
  });

  it("holds a syllable on over the notes marked as held", () => {
    const [syllable] = sungSyllables([sung("the", 0, BEAT), sung("-", BEAT, BEAT)]);
    expect(syllable).toMatchObject({ text: "the", heldTicks: 2 * BEAT });
    expect(checked([sung("the", 0, BEAT), sung("-", BEAT, BEAT)]).findings).toHaveLength(1);
  });

  it("does not judge a word sung on more notes than it has syllables, nor a note singing several words", () => {
    const answers = fakeAnswers({ sky: [P] });
    const words: SungWord[] = [{ key: "sky", syllables: sungSyllables([sung("sk", 0, BEAT), sung("y", BEAT, BEAT)]) }];
    const check = lyricStressCheck({ trackId: TRACK, words, answers, meter: FOUR_FOUR });
    expect(check.notLinedUp).toEqual(["sky (1 syllables on 2 notes)"]);
    expect(checked([sung("in the", 0, 2 * BEAT)]).shared).toBe(1);
  });
});

describe("words on notes", () => {
  it("are joined from their syllables into the longest word a source knows", () => {
    const syllables = sungSyllables([sung("a", 0, BEAT), sung("bove", BEAT, BEAT), sung("the", 2 * BEAT, BEAT), sung("sing", 3 * BEAT, BEAT), sung("ing", BAR, BEAT)]);
    expect(wordsJoined(syllables, isFakeWord).map((word) => word.key)).toEqual(["above", "the", "singing"]);
    expect(candidateWords(syllables)).toEqual(expect.arrayContaining(["a", "above", "abovethe", "abovethesing", "singing"]));
  });

  it("are lined up with the words as written, when given", () => {
    const syllables = sungSyllables([sung("ca", 0, BEAT), sung("sa", BEAT, BEAT), sung("can", 2 * BEAT, BEAT), sung("ción", 3 * BEAT, BEAT)]);
    const linedUp = wordsLinedUp(syllables, "¡Casa, canción!", FOUR_FOUR);
    expect("words" in linedUp && linedUp.words.map((word) => [word.key, word.syllables.length])).toEqual([["casa", 2], ["canción", 2]]);
    expect(wordsLinedUp(syllables, "casa cantar", FOUR_FOUR)).toEqual({ mismatch: 'the word "cantar" does not match the syllables sung from bar 1 beat 3 ("can")' });
    const shared = sungSyllables([sung("in the", 0, BEAT), sung("sky", BEAT, BEAT)]);
    expect("words" in wordsLinedUp(shared, "in the sky", FOUR_FOUR)).toBe(true);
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
    const notes = Array.from({ length: 32 * 4 }, (_, beat) => sung(beat % 2 === 0 ? "the" : "glorp" + beat, beat * BEAT, BEAT));
    const answers = new Map<string, StressAnswer>([...FAKE_WORDS, ...notes.filter((note) => note.lyric !== "the").map((note) => [note.lyric, UNKNOWN] as const)]);
    const check = checked(notes, answers);
    expect(check.findings.length).toBeGreaterThan(MOST_FINDINGS_TOLD);
    const told = stressCheckTold(check, "on Vocals, bars 1 to 32");
    expect(told).toContain(`and ${check.findings.length - MOST_FINDINGS_TOLD} more`);
    expect(told.length).toBeLessThan(MOST_RESULT_CHARACTERS);
  });
});
