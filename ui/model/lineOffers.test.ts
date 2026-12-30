import { describe, expect, it } from "vitest";
import type { LyricsCard, NoteView, ProjectView } from "../bridge";
import { emptyProject, track } from "../testing/fakeBridge";
import { cardOf, historyOf, usersCardOf } from "./lyrics";
import { lineOffered, lineOffersAsked, lineOfferSaved, lineOfferTold, offerStanding, placesSung, withLineUsed, type LineOffer, type LineOffersAsked } from "./lineOffers";
import { askedOneByOne, known, UNKNOWN, type Stress, type StressBatch } from "./wordStress/port";

const BEAT = emptyProject.ticksPerBeat;
const BAR = emptyProject.ticksPerBar;

let nextId = 1;
const sung = (lyric: string, startTick: number, durationTicks: number, trackId = 1): NoteView => ({
  clipId: 1,
  noteId: nextId++,
  trackId,
  pitch: 60,
  startTick,
  durationTicks,
  velocity: 100,
  lyric,
});

const withNotes = (notes: readonly NoteView[]): ProjectView => ({ ...emptyProject, tracks: [track(1, "Lead"), track(2, "Harmony")], trackId: 1, notes: [...notes] });

const blueSkyAt = (tick: number, trackId = 1) => [sung("blue", tick, 2 * BEAT, trackId), sung("sky", tick + 2 * BEAT, 2 * BEAT, trackId)];

const DICTIONARY: Record<string, Stress[]> = {
  the: ["unstressed"],
  a: ["unstressed"],
  sky: ["primary"],
  blue: ["primary"],
  clear: ["primary"],
  grey: ["primary"],
  singing: ["primary", "unstressed"],
};

const asked: string[][] = [];
const fakeEnglish: StressBatch = (() => {
  const oneByOne = askedOneByOne({ name: "fake English", stressOf: async (word) => (DICTIONARY[word] ? known("fake English", DICTIONARY[word]) : UNKNOWN) });
  return {
    name: oneByOne.name,
    stressesOf: (words, language) => {
      asked.push([...words]);
      return oneByOne.stressesOf(words, language);
    },
  };
})();

const card = (lines: string[]): LyricsCard => usersCardOf(4, 1_000, { title: "Mine", sections: [{ name: "Intro", lines: ["oh"] }, { name: "Verse 1", lines }] });

const input = (more: Record<string, unknown> = {}) => ({ card: 4, section: 2, line: 2, lines: ["clear sky", "grey sky"], language: "en", ...more });

const refusalOf = (more: Record<string, unknown>, cards = [card(["first line", "blue sky"])]) => {
  const checked = lineOffersAsked(input(more), cards);
  return "refusal" in checked ? checked.refusal : null;
};

const offer = async (lines: string[], project: ProjectView, cards = [card(["first line", "blue sky"])]): Promise<LineOffer> => {
  const checked = lineOffersAsked(input({ lines }), cards);
  if ("refusal" in checked) throw new Error(checked.refusal);
  return lineOffered(project, checked.request, fakeEnglish);
};

describe("what Claude asks to offer", () => {
  it("names the card, section and line counted from 1", () => {
    expect(lineOffersAsked(input(), [card(["first line", "blue sky"])])).toEqual({
      request: { card: 4, section: 1, line: 1, sectionName: "Verse 1", was: "blue sky", lines: ["clear sky", "grey sky"], language: "en" } satisfies LineOffersAsked,
    });
  });

  it.each([
    [{ card: 9 }, "there is no lyrics card 9"],
    [{ section: 3 }, "has sections 1 to 2"],
    [{ section: 0 }, "has sections 1 to 2"],
    [{ line: 3 }, "has lines 1 to 2"],
    [{ lines: ["clear sky"] }, "2 or 3 other lines"],
    [{ lines: ["a", "b", "c", "d"] }, "2 or 3 other lines"],
    [{ lines: ["clear sky", " "] }, "must have words"],
    [{ lines: ["clear\nsky", "grey sky"] }, "no line break"],
    [{ lines: ["blue sky", "grey sky"] }, "differ from the line as it is now"],
    [{ lines: ["grey sky", "grey sky "] }, "differ from each other"],
    [{ language: "fr" }, "language must be one of"],
    [{ line: 1.5 }, "whole numbers"],
  ])("refuses %j", (more, why) => {
    expect(refusalOf(more)).toContain(why);
  });

  it("refuses a blank line", () => {
    expect(refusalOf({}, [card(["first line", "  "])])).toContain("is blank");
  });
});

describe("where a line is sung", () => {
  it("finds every place on every track whose sung syllables spell the line", () => {
    const project = withNotes([sung("oh", 0, BEAT), ...blueSkyAt(BAR), ...blueSkyAt(3 * BAR), ...blueSkyAt(BAR, 2)]);
    expect(placesSung(project, "Blue, sky!").map(({ trackName, words }) => [trackName, words[0].syllables[0].startTick])).toEqual([
      ["Lead", BAR],
      ["Lead", 3 * BAR],
      ["Harmony", BAR],
    ]);
  });

  it("finds nothing where only part of the line is sung", () => {
    expect(placesSung(withNotes([sung("blue", 0, BEAT)]), "blue sky")).toEqual([]);
  });
});

describe("judging each line before it is offered", () => {
  const project = withNotes(blueSkyAt(0));

  it("passes a line whose stresses fall right on the notes the line is sung on", async () => {
    const { offered } = await offer(["clear sky", "grey sky"], project);
    expect(offered.map(({ verdict }) => verdict.kind)).toEqual(["fits", "fits"]);
    expect(offered[0].verdict.told).toBe("its stresses fall right where the line is sung (Lead, bar 1)");
  });

  it("fails a line whose weak word lands held on the bar's first beat", async () => {
    const { offered } = await offer(["the sky", "clear sky"], project);
    expect(offered[0].verdict).toEqual({ kind: "fallsWrong", told: expect.stringMatching(/^"the" on Lead, bar 1 beat 1: a weak syllable held on a strong beat/) });
    expect(offered[1].verdict.kind).toBe("fits");
  });

  it("fails a line with more syllables than the line has notes", async () => {
    const { offered } = await offer(["the singing", "clear sky"], project);
    expect(offered[0].verdict).toEqual({ kind: "doesNotFit", told: "3 syllables, but the line is sung on 2 syllables of notes (Lead, bar 1)" });
  });

  it("does not check a line with a word SAW cannot say", async () => {
    const { offered } = await offer(["zorp sky", "clear sky"], project);
    expect(offered[0].verdict).toEqual({ kind: "notChecked", told: 'SAW does not know how to say "zorp"' });
  });

  it("does not check a line that is not sung on any notes, and asks for no stresses", async () => {
    asked.length = 0;
    const { offered } = await offer(["the sky", "clear sky"], withNotes([]));
    expect(offered.map(({ verdict }) => verdict.kind)).toEqual(["notChecked", "notChecked"]);
    expect(offered[0].verdict.told).toContain("not sung on any notes yet");
    expect(asked).toEqual([]);
  });

  it("fails a line that falls wrong in any one of the places it is sung", async () => {
    const offTheBeat = [sung("blue", BEAT, BEAT), sung("sky", 2 * BEAT, 2 * BEAT)];
    const twice = withNotes([...offTheBeat, ...blueSkyAt(4 * BAR)]);
    const { offered } = await offer(["the sky", "clear sky"], twice);
    expect(offered[0].verdict).toEqual({ kind: "fallsWrong", told: expect.stringContaining('"the" on Lead, bar 5 beat 1') });
    expect(offered[1].verdict.kind).toBe("fits");
  });

  it("tells the worst verdict of all the places the line is sung, whatever their order", async () => {
    const onOneNote = sung("blue sky", 0, 4 * BEAT);
    const { offered } = await offer(["the sky", "clear sky"], withNotes([onOneNote, ...blueSkyAt(4 * BAR)]));
    expect(offered[0].verdict.kind).toBe("fallsWrong");
    expect(offered[1].verdict.kind).toBe("doesNotFit");
  });

  it("asks for every word's stresses in one batch", async () => {
    asked.length = 0;
    await offer(["clear sky", "grey sky"], project);
    expect(asked).toEqual([["clear", "sky", "grey"]]);
  });
});

describe("what Claude and the saved chat are told", () => {
  it("says which lines passed and which did not", async () => {
    const offered = await offer(["the sky", "clear sky"], withNotes(blueSkyAt(0)));
    const told = lineOfferTold(offered);
    expect(told).toContain('under line 2 of Verse 1 on lyrics card 4 ("blue sky")');
    expect(told).toContain('"the sky": stress falls wrong, "the" on Lead');
    expect(told).toContain('"clear sky": fits, its stresses fall right');
    expect(lineOfferSaved({ ...offered, sectionName: "  " })).toContain("line 2 of Section 2 on lyrics card 4");
    expect(lineOfferSaved(offered)).toBe('Offered other lines for line 2 of Verse 1 on lyrics card 4 ("blue sky"): "the sky" (stress falls wrong), "clear sky" (fits)');
  });
});

describe("using an offered line", () => {
  const offered: LineOffer = {
    card: 4,
    section: 1,
    line: 1,
    sectionName: "Verse 1",
    was: "blue sky",
    offered: [
      { words: "clear sky", verdict: { kind: "fits", told: "" } },
      { words: "grey sky", verdict: { kind: "fits", told: "" } },
    ],
  };
  const mine = card(["first line", "blue sky", "last line"]);

  it("changes only that line and keeps the line it replaced in the card's versions", () => {
    const used = withLineUsed(mine, offered, "clear sky", 2_000);
    expect(used.yours.sections).toEqual([
      { name: "Intro", lines: ["oh"] },
      { name: "Verse 1", lines: ["first line", "clear sky", "last line"] },
    ]);
    expect(historyOf(used).map(({ lyrics }) => lyrics.sections[1].lines[1])).toContain("blue sky");
  });

  it("keeps unsaved edits as a version first, so nothing typed is lost", () => {
    const edited = { ...mine, yours: { ...mine.yours, title: "Mine, retitled" } };
    const used = withLineUsed(edited, offered, "clear sky", 2_000);
    expect(used.versions.at(-1)).toEqual({ saved: 2_000, lyrics: edited.yours });
    expect(used.yours.title).toBe("Mine, retitled");
  });

  it("works on a card Claude wrote too", () => {
    const claudes = cardOf(4, 1_000, mine.yours);
    const used = withLineUsed(claudes, offered, "grey sky", 2_000);
    expect(used.yours.sections[1].lines[1]).toBe("grey sky");
    expect(used.claudes).toEqual(claudes.claudes);
  });

  it("switches to another offered line, keeping the first one used as a version", () => {
    const first = withLineUsed(mine, offered, "clear sky", 2_000);
    const second = withLineUsed(first, offered, "grey sky", 3_000);
    expect(second.yours.sections[1].lines[1]).toBe("grey sky");
    expect(second.versions.at(-1)?.lyrics.sections[1].lines[1]).toBe("clear sky");
    expect(offerStanding(second, offered)).toEqual({ kind: "inCard", words: "grey sky" });
  });

  it("leaves a line the user has changed since alone", () => {
    const changed = { ...mine, yours: { ...mine.yours, sections: [mine.yours.sections[0], { name: "Verse 1", lines: ["first line", "my own sky", "last line"] }] } };
    expect(withLineUsed(changed, offered, "clear sky", 2_000)).toBe(changed);
    expect(offerStanding(changed, offered)).toEqual({ kind: "changed" });
    expect(offerStanding(undefined, offered)).toEqual({ kind: "changed" });
  });

  it("uses nothing that was not offered", () => {
    expect(withLineUsed(mine, offered, "something else", 2_000)).toBe(mine);
  });
});
