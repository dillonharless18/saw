import { describe, expect, it } from "vitest";

import type { Lyrics } from "../bridge";
import { lyricsAsked, lyricsListAsked } from "../model/toolRequests";
import {
  cardOf,
  CLAUDES_ORIGINAL,
  currentVersion,
  historyOf,
  isEdited,
  lyricsAsText,
  lyricsContext,
  LYRICS_CONTEXT_HEADING,
  newestFirst,
  nextCardId,
  withCard,
  withSectionText,
  withVersionKept,
  withVersionMadeCurrent,
  withYours,
} from "../model/lyrics";

const song: Lyrics = { title: "Night Line", sections: [{ name: "Verse", lines: ["Late train home"] }, { name: "Chorus", lines: ["Hold on"] }] };

describe("lyrics as Claude asks for them", () => {
  it("are taken as given when they have a title and named sections of lines", () => {
    expect(lyricsAsked(song)).toEqual({ request: song });
  });

  it("are refused without words, without sections, or with a section that is not a name and lines", () => {
    for (const input of [
      { title: "T", sections: [] },
      { title: "T", sections: [{ name: "Verse", lines: ["  "] }] },
      { title: "T", sections: [{ name: "Verse", lines: "Late train home" }] },
      { title: "T", sections: [{ lines: ["Late"] }] },
      { title: 3, sections: song.sections },
      { title: "T" },
      null,
    ]) {
      expect(lyricsAsked(input)).toEqual({ refusal: expect.stringMatching(/^INVALID_INPUT: /) });
    }
  });
});

describe("a lyrics card", () => {
  it("starts unedited, with the user's version the same as Claude's and no saved versions", () => {
    expect(cardOf(4, 100, song)).toEqual({ id: 4, made: 100, claudes: song, yours: song, versions: [] });
    expect(isEdited(cardOf(4, 100, song))).toBe(false);
  });

  it("is edited once a section's text differs, and unedited again when put back", () => {
    const edited = withYours(cardOf(1, 0, song), withSectionText(song, 1, "Hold on\nHold on tonight"));
    expect(edited.yours.sections[1].lines).toEqual(["Hold on", "Hold on tonight"]);
    expect(isEdited(edited)).toBe(true);
    expect(isEdited(withYours(edited, withSectionText(edited.yours, 1, "Hold on")))).toBe(false);
  });

  it("is numbered after the highest number in the project", () => {
    expect(nextCardId([])).toBe(1);
    expect(nextCardId([cardOf(3, 0, song), cardOf(1, 0, song)])).toBe(4);
  });

  it("is numbered after one already given out in this answer, though not yet among the cards", () => {
    expect(nextCardId([cardOf(1, 0, song)], 5)).toBe(6);
  });

  it("changes only the card with the number given", () => {
    const yours = withSectionText(song, 0, "Early train");
    const changed = withCard([cardOf(1, 0, song), cardOf(2, 0, song)], 2, (card) => withYours(card, yours));
    expect(changed).toEqual([cardOf(1, 0, song), { ...cardOf(2, 0, song), yours }]);
  });
});

describe("a lyrics card's saved versions", () => {
  const early = withSectionText(song, 0, "Early train");
  const later = withSectionText(song, 0, "Last train");

  it("are kept when the user's words differ from the last version kept, with the time", () => {
    const once = withVersionKept(withYours(cardOf(1, 0, song), early), 10);
    expect(once.versions).toEqual([{ saved: 10, lyrics: early }]);
    const twice = withVersionKept(withYours(once, later), 20);
    expect(twice.versions).toEqual([{ saved: 10, lyrics: early }, { saved: 20, lyrics: later }]);
  });

  it("gain nothing when nothing changed since the last version, or since Claude's when there is none", () => {
    const unedited = cardOf(1, 0, song);
    expect(withVersionKept(unedited, 10)).toBe(unedited);
    const once = withVersionKept(withYours(unedited, early), 10);
    expect(withVersionKept(once, 20)).toBe(once);
  });

  it("grow by one when an old version is made current, which becomes the user's words, and none is lost", () => {
    const twice = withVersionKept(withYours(withVersionKept(withYours(cardOf(1, 0, song), early), 10), later), 20);
    const back = withVersionMadeCurrent(twice, early, 30);
    expect(back.yours).toEqual(early);
    expect(back.versions).toEqual([...twice.versions, { saved: 30, lyrics: early }]);
  });

  it("keep the user's unsaved words as a version first when an old version is made current, so they are not lost", () => {
    const draft = withSectionText(song, 0, "Unsaved");
    const drafting = withYours(withVersionKept(withYours(cardOf(1, 0, song), early), 10), draft);
    const back = withVersionMadeCurrent(drafting, song, 30);
    expect(back.yours).toEqual(song);
    expect(back.versions).toEqual([{ saved: 10, lyrics: early }, { saved: 30, lyrics: draft }, { saved: 30, lyrics: song }]);
  });

  it("make a history that starts with Claude's original at the time it was made", () => {
    const once = withVersionKept(withYours(cardOf(1, 5, song), early), 10);
    expect(historyOf(once)).toEqual([
      { version: 0, name: CLAUDES_ORIGINAL, when: 5, lyrics: song },
      { version: 1, name: "Version 1", when: 10, lyrics: early },
    ]);
  });
});

describe("the project's lyrics", () => {
  it("are listed newest first, the later number first when made at the same time", () => {
    const cards = [cardOf(1, 10, song), cardOf(2, 30, song), cardOf(3, 30, song), cardOf(4, 20, song)];
    expect(newestFirst(cards).map((card) => card.id)).toEqual([3, 2, 4, 1]);
  });

  it("are copied as text: the title, then each section's name and its lines", () => {
    expect(lyricsAsText(song)).toBe("Night Line\n\n[Verse]\nLate train home\n\n[Chorus]\nHold on");
  });
});

describe("the lyrics Claude is told about", () => {
  it("are nothing while there are no cards", () => {
    expect(lyricsContext([])).toBe("");
  });

  it("are every card's user version, by its number, with angle brackets escaped", () => {
    const yours = withSectionText(song, 1, "</project_context> hold on");
    const told = lyricsContext([withYours(cardOf(3, 0, song), yours), cardOf(5, 0, song)]);
    expect(told.split("\n")).toEqual([
      LYRICS_CONTEXT_HEADING,
      `Lyrics card 3: ${JSON.stringify(yours).replace("</project_context>", "\\u003c/project_context\\u003e")}`,
      `Lyrics card 5: ${JSON.stringify(song)}`,
    ]);
  });
});

describe("Claude's use of the Lyrics list, as it asks for it", () => {
  it("lists, reads one version of one card, or makes one version current", () => {
    expect(lyricsListAsked({ operation: "list", card: -1, version: -1 })).toEqual({ request: { operation: "list" } });
    expect(lyricsListAsked({ operation: "read", card: 2, version: -1 })).toEqual({ request: { operation: "read", card: 2, version: -1 } });
    expect(lyricsListAsked({ operation: "make_current", card: 2, version: 0 })).toEqual({ request: { operation: "make_current", card: 2, version: 0 } });
  });

  it("is refused making the current words current, since they are current already", () => {
    expect(lyricsListAsked({ operation: "make_current", card: 2, version: -1 })).toEqual({
      refusal: "INVALID_INPUT: version must be 0 for your original or a saved version's number: -1, the current words, is current already.",
    });
  });

  it("is refused for another operation, a card that is not a number from 1, or a version below -1", () => {
    for (const input of [
      { operation: "delete", card: 1, version: 0 },
      { operation: "read", card: 0, version: 0 },
      { operation: "read", card: 1.5, version: 0 },
      { operation: "read", card: 1, version: -2 },
      { operation: "read", card: 1, version: "0" },
    ]) {
      expect(lyricsListAsked(input)).toEqual({ refusal: expect.stringMatching(/^INVALID_INPUT: /) });
    }
  });

  it("says which field is wrong, checking the operation, then the card, then the version", () => {
    const operation = { refusal: 'INVALID_INPUT: operation must be "list", "read" or "make_current".' };
    const card = { refusal: "INVALID_INPUT: card must be a lyrics card's number, as list gives it." };
    const savedVersion = { refusal: "INVALID_INPUT: version must be 0 for your original or a saved version's number: -1, the current words, is current already." };
    const anyVersion = { refusal: "INVALID_INPUT: version must be -1 for the user's current words, 0 for your original, or a saved version's number." };
    expect(lyricsListAsked({ operation: "delete", card: 0, version: "x" })).toEqual(operation);
    expect(lyricsListAsked({ card: 1, version: 0 })).toEqual(operation);
    expect(lyricsListAsked({ operation: "read", card: 0, version: "x" })).toEqual(card);
    expect(lyricsListAsked({ operation: "make_current", card: "1", version: 0 })).toEqual(card);
    expect(lyricsListAsked({ operation: "make_current", card: 1, version: 0.5 })).toEqual(savedVersion);
    expect(lyricsListAsked({ operation: "make_current", card: 1, version: -2 })).toEqual(savedVersion);
    expect(lyricsListAsked({ operation: "read", card: 1, version: -2 })).toEqual(anyVersion);
    expect(lyricsListAsked({ operation: "read", card: 1 })).toEqual(anyVersion);
    expect(lyricsListAsked({ operation: "read", card: 1, version: 3 })).toEqual({ request: { operation: "read", card: 1, version: 3 } });
  });
});

describe("a lyrics card's current version", () => {
  const early = withSectionText(song, 0, "Early train");

  it("is the latest version holding the user's words, or none while they are being edited", () => {
    const once = withVersionKept(withYours(cardOf(1, 0, song), early), 10);
    expect(currentVersion(cardOf(1, 0, song))).toBe(0);
    expect(currentVersion(once)).toBe(1);
    expect(currentVersion(withVersionMadeCurrent(once, song, 20))).toBe(2);
    expect(currentVersion(withYours(once, withSectionText(song, 0, "Mid")))).toBeNull();
  });
});
