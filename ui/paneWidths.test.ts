import { describe, expect, it } from "vitest";

import { DEFAULT_PANE_WIDTHS, KEY_STEP_PX, paneWidthsAfter, paneWidthsAskedInWords, widthAfterDrag, widthAfterKey, withPaneWidth } from "./paneWidths";

describe("a pane's width", () => {
  it("follows the drag: the track list widens to the right, the chat to the left", () => {
    expect(widthAfterDrag("trackList", 280, 40)).toBe(320);
    expect(widthAfterDrag("trackList", 280, -40)).toBe(240);
    expect(widthAfterDrag("chat", 340, -60)).toBe(400);
    expect(widthAfterDrag("chat", 340, 30)).toBe(310);
  });

  it("stops at its least and most width however far the drag goes", () => {
    expect(widthAfterDrag("trackList", 280, -500)).toBe(200);
    expect(widthAfterDrag("trackList", 280, 500)).toBe(480);
    expect(widthAfterDrag("chat", 340, 500)).toBe(280);
    expect(widthAfterDrag("chat", 340, -500)).toBe(600);
    expect(withPaneWidth(DEFAULT_PANE_WIDTHS, "chat", 9000)).toEqual({ trackList: 280, chat: 600 });
  });

  it("moves its edge a step with the arrow keys, and to the least and most with Home and End", () => {
    expect(widthAfterKey("trackList", 280, "ArrowRight")).toBe(280 + KEY_STEP_PX);
    expect(widthAfterKey("trackList", 280, "ArrowLeft")).toBe(280 - KEY_STEP_PX);
    expect(widthAfterKey("chat", 340, "ArrowLeft")).toBe(340 + KEY_STEP_PX);
    expect(widthAfterKey("chat", 340, "ArrowRight")).toBe(340 - KEY_STEP_PX);
    expect(widthAfterKey("chat", 340, "Home")).toBe(280);
    expect(widthAfterKey("trackList", 280, "End")).toBe(480);
    expect(widthAfterKey("trackList", 480, "ArrowRight")).toBe(480);
    expect(widthAfterKey("trackList", 280, "ArrowUp")).toBeNull();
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
