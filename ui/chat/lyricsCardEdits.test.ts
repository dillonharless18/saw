import { describe, expect, it } from "vitest";

import type { Lyrics } from "../bridge";
import {
  CLAUDES_ORIGINAL,
  NEW_LYRICS,
  cardOf,
  historyOf,
  isEdited,
  HELP_WITH_THEIR_WORDS,
  lyricsContext,
  pastedParts,
  sectionLabels,
  withoutUntouchedNew,
  usersCardOf,
  withPaste,
  withSectionAdded,
  withSectionMoved,
  withSectionName,
  withSectionRemoved,
  withTitle,
  withVersionKept,
  withYours,
} from "../model/lyrics";
import { seededRandom } from "../testing/seededRandom";

const song: Lyrics = {
  title: "Night Line",
  sections: [
    { name: "Verse", lines: ["Late train home"] },
    { name: "Chorus", lines: ["Hold on"] },
    { name: "Bridge", lines: ["Lights go by"] },
  ],
};
const names = (lyrics: Lyrics) => lyrics.sections.map((section) => section.name);

describe("changing a card's shape", () => {
  it("renames the title and a section, leaving the words", () => {
    const renamed = withSectionName(withTitle(song, "Last Train"), 1, "Hook");
    expect(renamed.title).toBe("Last Train");
    expect(names(renamed)).toEqual(["Verse", "Hook", "Bridge"]);
    expect(renamed.sections[1].lines).toEqual(["Hold on"]);
  });

  it("adds an empty section at the end with a plain name by its place", () => {
    const added = withSectionAdded(song);
    expect(added.sections.at(-1)).toEqual({ name: "Section 4", lines: [""] });
    expect(added.sections.slice(0, 3)).toEqual(song.sections);
  });

  it("removes a section", () => {
    expect(names(withSectionRemoved(song, 1))).toEqual(["Verse", "Bridge"]);
  });

  it("moves a section up or down one place, and not past either end", () => {
    expect(names(withSectionMoved(song, 1, -1))).toEqual(["Chorus", "Verse", "Bridge"]);
    expect(names(withSectionMoved(song, 1, 1))).toEqual(["Verse", "Bridge", "Chorus"]);
    expect(withSectionMoved(song, 0, -1)).toEqual(song);
    expect(withSectionMoved(song, 2, 1)).toEqual(song);
  });
});

describe("a section's name for a screen reader", () => {
  it("is its name, or its place when two share a name or it has none", () => {
    const repeated: Lyrics = { title: "T", sections: [{ name: "Chorus", lines: [] }, { name: "Verse", lines: [] }, { name: "Chorus", lines: [] }, { name: " ", lines: [] }] };
    expect(sectionLabels(repeated)).toEqual(["Chorus, Section 1", "Verse", "Chorus, Section 3", "Section 4"]);
  });
});

describe("a card the user started", () => {
  it("is dropped when it is still the empty New Lyrics card, and kept once it is touched", () => {
    const untouched = usersCardOf(1, 0, NEW_LYRICS);
    const retitled = withYours(usersCardOf(2, 0, NEW_LYRICS), withTitle(NEW_LYRICS, "Mine"));
    expect(withoutUntouchedNew([cardOf(3, 0, song), untouched, retitled])).toEqual([cardOf(3, 0, song), retitled]);
  });

  it("has no Claude's words, and its first version is the user's own", () => {
    const card = usersCardOf(5, 100, song);
    expect(card).toEqual({ id: 5, made: 100, yours: song, versions: [{ saved: 100, lyrics: song }] });
    expect(historyOf(card).map((kept) => kept.name)).toEqual(["Version 1"]);
    expect(historyOf(card).map((kept) => kept.version)).toEqual([1]);
  });

  it("starts empty from New Lyrics with no version until it has words", () => {
    const card = usersCardOf(1, 100, NEW_LYRICS);
    expect(card.versions).toEqual([]);
    expect(historyOf(card)).toEqual([]);
    expect(withVersionKept(card, 200)).toEqual(card);
    const typed = withYours(card, { ...NEW_LYRICS, sections: [{ name: "Section 1", lines: ["My own line"] }] });
    expect(withVersionKept(typed, 200).versions.map((kept) => kept.saved)).toEqual([200]);
  });

  it("is never edited from Claude's, since there is no Claude's", () => {
    const card = withYours(usersCardOf(1, 0, song), withTitle(song, "Other"));
    expect(isEdited(card)).toBe(false);
    expect(historyOf(card).some((kept) => kept.name === CLAUDES_ORIGINAL)).toBe(false);
  });

  it("tells Claude to help with the user's own words only when a card the user started is there", () => {
    expect(lyricsContext([cardOf(1, 0, song), usersCardOf(2, 0, song)])).toContain(HELP_WITH_THEIR_WORDS);
    expect(lyricsContext([cardOf(1, 0, song)])).not.toContain(HELP_WITH_THEIR_WORDS);
  });

  it("is told to Claude as started by the user; Claude's own cards are not", () => {
    const context = lyricsContext([cardOf(1, 0, song), usersCardOf(2, 0, song)]);
    expect(context).toContain("Lyrics card 1: {");
    expect(context).toContain("Lyrics card 2, started by the user: {");
  });
});

const NEW = NEW_LYRICS;
const pastedIntoNew = (text: string) => withPaste(NEW, 0, 0, 0, text);

describe("pasting a whole lyric", () => {
  it("splits it at headings in brackets, with a colon, or alone on their line", () => {
    const text = "[Verse 1]\nLate train home\nCity asleep\n\nChorus:\nHold on\n\nBridge\nLights go by";
    expect(pastedIntoNew(text)?.sections).toEqual([
      { name: "Verse 1", lines: ["Late train home", "City asleep"] },
      { name: "Chorus", lines: ["Hold on"] },
      { name: "Bridge", lines: ["Lights go by"] },
    ]);
  });

  it("with no headings, parts the sections at blank lines and gives them plain names", () => {
    expect(pastedIntoNew("Late train home\r\nCity asleep\r\n\r\n\r\nHold on\rHold on")?.sections).toEqual([
      { name: "Section 1", lines: ["Late train home", "City asleep"] },
      { name: "Section 2", lines: ["Hold on", "Hold on"] },
    ]);
  });

  it("keeps lines before the first heading in the section pasted into", () => {
    expect(pastedIntoNew("Intro words\n[Chorus]\nHold on")?.sections).toEqual([
      { name: "Section 1", lines: ["Intro words"] },
      { name: "Chorus", lines: ["Hold on"] },
    ]);
  });

  it("pastes plain lines with no heading and no blank line as typed text, leaving it to the box", () => {
    expect(pastedIntoNew("Just a line\nand another")).toBeNull();
    expect(pastedParts("Just a line")).toEqual([{ heading: null, lines: ["Just a line"] }]);
  });

  it("splices into the middle of a section: the words before stay, the words after follow the last part", () => {
    const into: Lyrics = { title: "T", sections: [{ name: "Verse", lines: ["one two", "three"] }, { name: "Outro", lines: ["end"] }] };
    const pasted = withPaste(into, 0, 3, 4, "A\n\nB");
    expect(pasted?.sections).toEqual([
      { name: "Verse", lines: ["oneA"] },
      { name: "Section 2", lines: ["Btwo", "three"] },
      { name: "Outro", lines: ["end"] },
    ]);
  });

  it("takes a line that only looks like a lyric, such as one sung word, as words, not a heading", () => {
    expect(pastedIntoNew("Hallelujah\n\nOh my:\nyes")?.sections).toEqual([
      { name: "Section 1", lines: ["Hallelujah"] },
      { name: "Section 2", lines: ["Oh my:", "yes"] },
    ]);
  });
});

const WORDS = ["late", "train", "home", "hold", "on", "[x]", "chorus", "Verse:", "  spaced  ", "é", "light"];
const ONE_WORD_LINES = ["Hallelujah", "(Hook)", "Oh:", "[x] y", "light"];
const HEADINGS: readonly (readonly [string, string])[] = [
  ["[Verse 1]", "Verse 1"],
  ["Chorus:", "Chorus"],
  ["Bridge", "Bridge"],
  ["  [Pre-Chorus]  ", "Pre-Chorus"],
  ["verse 2", "verse 2"],
  ["Outro:", "Outro"],
  ["[Whatever I like]", "Whatever I like"],
];
const ENDS = ["\n", "\r\n", "\r"];

interface Pasted {
  text: string;
  sung: string[];
  headings: string[];
}

function aPastedLyric(random: () => number): Pasted {
  const pick = <T>(from: readonly T[]) => from[Math.floor(random() * from.length)];
  const end = pick(ENDS);
  const pasted: Pasted = { text: "", sung: [], headings: [] };
  const lines: string[] = [];
  const parts = 1 + Math.floor(random() * 4);
  for (let part = 0; part < parts; part++) {
    if (random() < 0.6) {
      const [line, name] = pick(HEADINGS);
      lines.push(line);
      pasted.headings.push(name);
    }
    for (let line = Math.floor(random() * 4); line > 0; line--) {
      const sung = random() < 0.2 ? pick(ONE_WORD_LINES) : Array.from({ length: 2 + Math.floor(random() * 3) }, () => pick(WORDS)).join(" ");
      lines.push(sung);
      pasted.sung.push(sung);
    }
    for (let blank = Math.floor(random() * 3); blank > 0; blank--) lines.push(random() < 0.5 ? "" : "  ");
  }
  return { ...pasted, text: lines.join(end) };
}

const isBlank = (line: string) => line.trim() === "";

describe("a pasted lyric, whatever its headings, line ends and blank lines", () => {
  it("lands with every sung line in the card, as typed and in order, and every heading as a section's name, in order", () => {
    const random = seededRandom(1718);
    for (let tries = 0; tries < 500; tries++) {
      const { text, sung, headings } = aPastedLyric(random);
      const card = withPaste(NEW, 0, 0, 0, text) ?? { ...NEW, sections: [{ name: "Section 1", lines: text.split(/\r\n|\r|\n/) }] };
      const cardLines = card.sections.flatMap((section) => section.lines).filter((line) => !isBlank(line));
      const named = names(card).filter((name) => !/^Section \d+$/.test(name));

      expect(cardLines, JSON.stringify(text)).toEqual(sung);
      expect(named, JSON.stringify(text)).toEqual(headings);
    }
  });
});

const squeezed = (lines: readonly string[]) => lines.join("").replace(/\s/g, "");

describe("a lyric pasted over a selection in a section with words", () => {
  it("keeps the words before the selection, then the pasted lines, then the words after, in order, and the other sections as they were", () => {
    const random = seededRandom(1817);
    for (let tries = 0; tries < 500; tries++) {
      const typed = ["Late train home", "City asleep tonight"].slice(0, 1 + Math.floor(random() * 2)).join("\n");
      const start = Math.floor(random() * (typed.length + 1));
      const end = start + Math.floor(random() * (typed.length - start + 1));
      const into: Lyrics = { title: "T", sections: [{ name: "Intro", lines: ["Hum"] }, { name: "Verse", lines: typed.split("\n") }, { name: "Outro", lines: ["End"] }] };
      const { text, sung } = aPastedLyric(random);
      const card = withPaste(into, 1, start, end, text);
      if (!card) continue;
      const spliced = card.sections.slice(1, -1).flatMap((section) => section.lines);

      expect(card.sections[0], JSON.stringify(text)).toEqual(into.sections[0]);
      expect(card.sections.at(-1), JSON.stringify(text)).toEqual(into.sections[2]);
      expect(squeezed(spliced), JSON.stringify([typed, start, end, text])).toBe(squeezed([typed.slice(0, start), ...sung, typed.slice(end)]));
    }
  });
});
