import { describe, expect, it } from "vitest";

import { howAccepted, pastStanding } from "./EarlierConversation";
import { onTracks, plural, tabText } from "./ProposalCard";

describe("a proposal card's words", () => {
  it("counts notes", () => {
    expect(plural(1)).toBe("1 note");
    expect(plural(0)).toBe("0 notes");
    expect(plural(12)).toBe("12 notes");
  });

  it("names a variation's tab by the key that picks it and its label, unless the label is just that number", () => {
    expect(tabText(0, "1")).toBe("1");
    expect(tabText(1, "Busy")).toBe("2 Busy");
  });

  it("says a proposal is on more than one track, leaving which ones to the track list", () => {
    expect(onTracks(1)).toBe("");
    expect(onTracks(3)).toBe(", on 3 tracks");
  });
});

describe("a card from an earlier session", () => {
  it("says how its proposal was accepted, if it was, and whether that was undone for good", () => {
    expect(howAccepted({ outcome: "accepted", variation: null, added: 2, undone: false })).toEqual({
      variation: null,
      added: 2,
      standing: "buried",
    });
    expect(howAccepted({ outcome: "accepted", variation: "Busy", added: 2, undone: true })).toEqual({
      variation: "Busy",
      added: 2,
      standing: "gone",
    });
    expect(howAccepted({ outcome: "discarded" })).toBeUndefined();
  });

  it("has no step left to undo: a settings change is in effect as far as anyone knows, or undone for good", () => {
    expect(pastStanding({ changes: [], undone: false })).toBe("buried");
    expect(pastStanding({ changes: [], undone: true })).toBe("gone");
  });
});
