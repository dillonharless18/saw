import { describe, expect, it } from "vitest";

import { DEFAULT_PANE_WIDTHS, KEY_STEP_PX, axisOf, paneWidthsAfter, paneWidthsAskedInWords, sizeAfterDrag, sizeAfterKey, songMapHeightInWords, withPaneWidth } from "./paneWidths";

describe("a pane's width", () => {
  it("follows the drag: the track list widens to the right, the chat to the left", () => {
    expect(sizeAfterDrag("trackList", 280, 40)).toBe(320);
    expect(sizeAfterDrag("trackList", 280, -40)).toBe(240);
    expect(sizeAfterDrag("chat", 340, -60)).toBe(400);
    expect(sizeAfterDrag("chat", 340, 30)).toBe(310);
  });

  it("stops at its least and most width however far the drag goes", () => {
    expect(sizeAfterDrag("trackList", 280, -500)).toBe(200);
    expect(sizeAfterDrag("trackList", 280, 500)).toBe(480);
    expect(sizeAfterDrag("chat", 340, 500)).toBe(280);
    expect(sizeAfterDrag("chat", 340, -500)).toBe(600);
    expect(withPaneWidth(DEFAULT_PANE_WIDTHS, "chat", 9000)).toEqual({ trackList: 280, chat: 600 });
  });

  it("moves its edge a step with the arrow keys, and to the least and most with Home and End", () => {
    expect(sizeAfterKey("trackList", 280, "ArrowRight")).toBe(280 + KEY_STEP_PX);
    expect(sizeAfterKey("trackList", 280, "ArrowLeft")).toBe(280 - KEY_STEP_PX);
    expect(sizeAfterKey("chat", 340, "ArrowLeft")).toBe(340 + KEY_STEP_PX);
    expect(sizeAfterKey("chat", 340, "ArrowRight")).toBe(340 - KEY_STEP_PX);
    expect(sizeAfterKey("chat", 340, "Home")).toBe(280);
    expect(sizeAfterKey("trackList", 280, "End")).toBe(480);
    expect(sizeAfterKey("trackList", 480, "ArrowRight")).toBe(480);
    expect(sizeAfterKey("trackList", 280, "ArrowUp")).toBeNull();
  });
});

describe("the song map's height", () => {
  it("is set along the window's height, growing as its bottom edge is dragged down", () => {
    expect(axisOf("songMap")).toBe("down");
    expect([axisOf("trackList"), axisOf("chat")]).toEqual(["across", "across"]);
    expect(sizeAfterDrag("songMap", 132, 60)).toBe(192);
    expect(sizeAfterDrag("songMap", 132, -40)).toBe(92);
  });

  it("stops at a few rows and at a most that leaves the editor room", () => {
    expect(sizeAfterDrag("songMap", 132, -500)).toBe(56);
    expect(sizeAfterDrag("songMap", 132, 500)).toBe(360);
  });

  it("moves a step with the up and down arrows, and to its least and most with Home and End", () => {
    expect(sizeAfterKey("songMap", 132, "ArrowDown")).toBe(132 + KEY_STEP_PX);
    expect(sizeAfterKey("songMap", 132, "ArrowUp")).toBe(132 - KEY_STEP_PX);
    expect(sizeAfterKey("songMap", 132, "Home")).toBe(56);
    expect(sizeAfterKey("songMap", 132, "End")).toBe(360);
    expect(sizeAfterKey("songMap", 132, "ArrowRight")).toBeNull();
  });

  it("is told in words when Claude sets it", () => {
    expect(songMapHeightInWords(240)).toBe("The song map is at most 240 pixels tall, kept with the project's layout and not an undo step");
  });
});

describe("pane widths Claude asks for", () => {
  it("change only the pane named", () => {
    expect(paneWidthsAfter(DEFAULT_PANE_WIDTHS, { trackList: 360, chat: null })).toEqual({ trackList: 360, chat: 340 });
    expect(paneWidthsAfter(DEFAULT_PANE_WIDTHS, { trackList: null, chat: 500 })).toEqual({ trackList: 280, chat: 500 });
  });

  it("are told in words, or not at all when none is asked", () => {
    expect(paneWidthsAskedInWords({ trackList: 360, chat: 500 })).toBe("The track list is 360 pixels wide and the chat is 500 pixels wide, kept with the project's layout and not an undo step");
    expect(paneWidthsAskedInWords({ trackList: null, chat: 300 })).toBe("The chat is 300 pixels wide, kept with the project's layout and not an undo step");
    expect(paneWidthsAskedInWords({ trackList: null, chat: null })).toBeNull();
  });
});
