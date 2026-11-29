import { describe, expect, it } from "vitest";

import { canClear, showsEmptyHint, type PanelState } from "./panelRules";

const idle: PanelState = { answering: false, confirmingClear: false, conversationLength: 2, keyReady: true };

describe("Clear chat", () => {
  it("is offered when there is something to clear", () => {
    expect(canClear(idle)).toBe(true);
  });

  it("is not offered with nothing to clear, while Claude is answering, or while it is being confirmed", () => {
    expect(canClear({ ...idle, conversationLength: 0 })).toBe(false);
    expect(canClear({ ...idle, answering: true })).toBe(false);
    expect(canClear({ ...idle, confirmingClear: true })).toBe(false);
  });
});

describe("the hint in an empty chat", () => {
  it("shows once a key is in use and nothing has been said", () => {
    expect(showsEmptyHint({ ...idle, conversationLength: 0 })).toBe(true);
  });

  it("goes once something is said, while Claude is answering, and while a key is being entered", () => {
    expect(showsEmptyHint(idle)).toBe(false);
    expect(showsEmptyHint({ ...idle, conversationLength: 0, answering: true })).toBe(false);
    expect(showsEmptyHint({ ...idle, conversationLength: 0, keyReady: false })).toBe(false);
  });
});
