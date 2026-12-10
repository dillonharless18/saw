import { describe, expect, it } from "vitest";

import type { SavedChatEntry } from "../bridge";
import { cardOf } from "../model/lyrics";
import { isWaitingForFirstSave } from "./waitingForFirstSave";

const said = {
  conversation: [
    { from: "user", text: "what is here?" },
    { from: "claude", text: "Two notes." },
  ] satisfies SavedChatEntry[],
  lyrics: [],
};

const lyricsAfterClearChat = { conversation: [], lyrics: [cardOf(1, 0, { title: "Night Line", sections: [] })] };

describe("a conversation waiting for the project's first save", () => {
  it("is one with something in it that had no folder to go to", () => {
    expect(isWaitingForFirstSave("waitingForFirstSave", said)).toBe(true);
  });

  it("is not an empty one, as after Clear chat", () => {
    expect(isWaitingForFirstSave("waitingForFirstSave", { conversation: [], lyrics: [] })).toBe(false);
  });

  it("is one cleared of its messages that still keeps lyrics", () => {
    expect(isWaitingForFirstSave("waitingForFirstSave", lyricsAfterClearChat)).toBe(true);
  });

  it("is not one that has not been written anywhere yet", () => {
    expect(isWaitingForFirstSave(null, said)).toBe(false);
  });

  it("is not one that was written", () => {
    expect(isWaitingForFirstSave("written", said)).toBe(false);
  });
});
