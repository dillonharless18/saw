import { describe, expect, it } from "vitest";

import { draftKey, draftPlaceholder, keepsEnterOutOfTheBox, type DraftKeyAction, type DraftKeyPress, type DraftState } from "./draftKeys";

const press = (key: string, more: Partial<DraftKeyPress> = {}): DraftKeyPress => ({
  key,
  shiftKey: false,
  repeat: false,
  composing: false,
  ...more,
});
const idle: DraftState = { typed: false, proposalOpen: false, answering: false, dictating: false };

describe("Enter in the question box", () => {
  const cases: [string, Partial<DraftKeyPress>, Partial<DraftState>, DraftKeyAction][] = [
    ["sends what is typed", {}, { typed: true }, "send"],
    ["sends what was dictated, as typed", {}, { typed: true, dictating: true }, "send"],
    ["sends what is typed while Claude is answering, in place of that reply", {}, { typed: true, answering: true }, "send"],
    ["sends what is typed rather than accepting an open proposal", {}, { typed: true, proposalOpen: true }, "send"],
    ["accepts an open proposal from an empty box", {}, { proposalOpen: true }, "acceptProposal"],
    ["does not accept on a held key", { repeat: true }, { proposalOpen: true }, "nothingToSend"],
    ["does not accept mid-reply, while the card is not on screen yet", {}, { proposalOpen: true, answering: true }, "nothingToSend"],
    ["does nothing from an empty box with nothing open", {}, {}, "nothingToSend"],
    ["is left to the box with Shift, for a new line", { shiftKey: true }, { typed: true }, "none"],
    ["is left to the box mid-composition", { composing: true }, { typed: true }, "none"],
  ];
  it.each(cases)("%s", (_, more, state, action) => {
    expect(draftKey(press("Enter", more), { ...idle, ...state })).toBe(action);
  });
});

describe("Escape in the question box", () => {
  const cases: [string, Partial<DraftKeyPress>, Partial<DraftState>, DraftKeyAction][] = [
    ["stops dictation first, even while Claude answers or a proposal is open", {}, { dictating: true, answering: true, proposalOpen: true }, "stopDictation"],
    ["stops Claude while it is answering, leaving any draft", {}, { answering: true, typed: true }, "stopClaude"],
    ["stops Claude rather than rejecting an open proposal", {}, { answering: true, proposalOpen: true }, "stopClaude"],
    ["rejects an open proposal from an empty box", {}, { proposalOpen: true }, "rejectProposal"],
    ["only leaves the box with a draft typed, even with a proposal open", {}, { proposalOpen: true, typed: true }, "leaveBox"],
    ["leaves the box with nothing open", {}, {}, "leaveBox"],
    ["is left to the box mid-composition", { composing: true }, { answering: true }, "none"],
  ];
  it.each(cases)("%s", (_, more, state, action) => {
    expect(draftKey(press("Escape", more), { ...idle, ...state })).toBe(action);
  });
});

describe("other keys in the question box", () => {
  it("are left to the box", () => {
    expect(draftKey(press("a"), { ...idle, typed: true, proposalOpen: true })).toBe("none");
  });
});

describe("which keys the box does not get", () => {
  it("is every Enter the panel acts on, so it never breaks the line, and no Escape", () => {
    const kept = (["send", "acceptProposal", "nothingToSend", "stopClaude", "rejectProposal", "leaveBox", "none"] as const).filter(
      keepsEnterOutOfTheBox,
    );
    expect(kept).toEqual(["send", "acceptProposal", "nothingToSend"]);
  });
});

describe("the question box's placeholder", () => {
  it("asks about the clip with nothing selected", () => {
    expect(draftPlaceholder(0)).toBe("Ask about the clip, or ask for a change");
  });

  it("asks about the selected note or notes", () => {
    expect(draftPlaceholder(1)).toBe("Ask about the selected note");
    expect(draftPlaceholder(3)).toBe("Ask about the 3 selected notes");
  });
});
