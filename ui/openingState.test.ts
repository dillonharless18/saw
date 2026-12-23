import { describe, expect, it } from "vitest";

import { AT_LAUNCH, NOTHING_OPENING, leavePromptNames, openingAfter, openingScreen, titleShown, type OpeningEvent, type OpeningState, type WindowShows } from "./openingState";

const dembow = { name: "dembow", started: 3, of: 10 };
const STILL = "Still starting a plugin. If it showed a window of its own, such as an update prompt, it may be waiting for your answer there.";
const after = (state: OpeningState, ...events: OpeningEvent[]) => events.reduce(openingAfter, state);

describe("what the window shows while a project opens", () => {
  it("shows nothing of the Untitled project at launch, before the core says whether it reopens one", () => {
    expect(openingScreen(AT_LAUNCH)).toEqual({ kind: "blank" });
    expect(openingScreen(after(AT_LAUNCH, { type: "began" }))).toEqual({ kind: "blank" });
  });

  it("shows the project when there is nothing to reopen at launch", () => {
    expect(openingScreen(after(AT_LAUNCH, { type: "began" }, { type: "ended" }))).toEqual({ kind: "project" });
  });

  it("still shows the project while Open's panel is up, before a folder is chosen", () => {
    expect(openingScreen(after(NOTHING_OPENING, { type: "began" }))).toEqual({ kind: "project" });
  });

  it("shows the name, the words and a bar of plugins started out of all once the core says it is opening", () => {
    expect(openingScreen(after(NOTHING_OPENING, { type: "began" }, { type: "told", opening: dembow }))).toEqual({
      kind: "loading",
      name: "dembow",
      words: "Opening “dembow”… starting plugins, 3 of 10.",
      progress: { started: 3, of: 10 },
    });
  });

  it("shows a spinner, not a bar, for a project with no plugins", () => {
    expect(openingScreen(after(AT_LAUNCH, { type: "began" }, { type: "told", opening: { name: "dembow", started: 0, of: 0 } }))).toEqual({
      kind: "loading",
      name: "dembow",
      words: "Opening “dembow”…",
      progress: null,
    });
  });

  it("adds that a plugin may be waiting on a window of its own after a long while, until the next plugin starts", () => {
    const longWhile = after(NOTHING_OPENING, { type: "began" }, { type: "told", opening: dembow }, { type: "aWhile" });
    expect(openingScreen(longWhile)).toMatchObject({ words: `Opening “dembow”… starting plugins, 3 of 10. ${STILL}` });
    expect(openingScreen(after(longWhile, { type: "told", opening: { ...dembow, started: 4 } }))).toMatchObject({
      words: "Opening “dembow”… starting plugins, 4 of 10.",
    });
  });

  it("goes back to the project when the open ends, however it ends", () => {
    expect(openingScreen(after(NOTHING_OPENING, { type: "began" }, { type: "told", opening: dembow }, { type: "ended" }))).toEqual({ kind: "project" });
  });

  it("ignores words from the core when nothing is opening", () => {
    expect(after(NOTHING_OPENING, { type: "told", opening: dembow })).toBe(NOTHING_OPENING);
    expect(after(NOTHING_OPENING, { type: "aWhile" })).toBe(NOTHING_OPENING);
  });
});

describe("the window's title while a project opens", () => {
  const loading: WindowShows = { kind: "loading", name: "dembow", words: "Opening “dembow”…", progress: null };

  it("names the project opening while the loading screen shows, edited or not", () => {
    expect(titleShown(loading, "Untitled", true)).toBe("dembow");
    expect(titleShown(loading, "Untitled", false)).toBe("dembow");
  });

  it("names the project shown, marked if edited, once nothing covers it", () => {
    expect(titleShown({ kind: "project" }, "groove", true)).toBe("groove — Edited");
  });

  it("names the project behind under the blank launch cover, which knows no name yet", () => {
    expect(titleShown({ kind: "blank" }, "Untitled", false)).toBe("Untitled");
  });
});

describe("the project the unsaved prompt names", () => {
  const loading: WindowShows = { kind: "loading", name: "dembow", words: "Opening “dembow”…", progress: null };

  it("is the one opening while the loading screen shows", () => {
    expect(leavePromptNames(loading, "groove")).toBe("dembow");
  });

  it("is the one shown when nothing covers it, and under the blank launch cover", () => {
    expect(leavePromptNames({ kind: "project" }, "groove")).toBe("groove");
    expect(leavePromptNames({ kind: "blank" }, "Untitled")).toBe("Untitled");
  });
});
