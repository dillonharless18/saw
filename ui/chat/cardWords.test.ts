import { describe, expect, it } from "vitest";

import type { KindOfChangeView, SetAsideView, TrackRow } from "../bridge";
import { howAccepted, pastStanding, type AcceptedCard } from "./entries";
import { decidedHeadline, onTracks, openHeadline, plural, tabText } from "./cardWords";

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

const KINDS: KindOfChangeView[] = [
  { kind: "added", wording: "new" },
  { kind: "removed", wording: "removed" },
];

const row = (name: string, added: number, removed: number): TrackRow => ({
  name,
  notes: added + removed,
  kinds: [
    { kind: "added", notes: added },
    { kind: "removed", notes: removed },
  ].filter((count) => count.notes > 0),
});

const accepted = (variation: string | null, tracks: readonly TrackRow[] | undefined, added = 0): AcceptedCard => ({ variation, added, standing: "latest", tracks });

const kept = (why: SetAsideView["why"]): SetAsideView => ({ id: 1, why, pickedForAll: 0, variations: [{ label: "" }], tracks: [], cantBringBack: null });

describe("a decided card's headline", () => {
  it("names the variation picked, the one track it changed and its counts", () => {
    expect(decidedHeadline(KINDS, "accepted", accepted("background", [row("Pluck", 40, 25)]), undefined)).toEqual({
      mark: "✓",
      words: "Accepted: background · Pluck, 40 new, 25 removed",
    });
  });

  it("counts the tracks when it changed more than one, and leaves out a track left unchanged", () => {
    const tracks = [row("Drums", 8, 0), row("Bass", 4, 2), row("Keys", 0, 0)];
    expect(decidedHeadline(KINDS, "accepted", accepted(null, tracks), undefined)?.words).toBe("Accepted: 2 tracks, 12 new, 2 removed");
  });

  it("says how many notes were written when an old chat saved no rows", () => {
    expect(decidedHeadline(KINDS, "accepted", accepted(null, undefined, 40), undefined)?.words).toBe("Accepted: 40 notes written");
    expect(decidedHeadline(KINDS, "accepted", accepted("Busy", undefined, 1), undefined)?.words).toBe("Accepted: Busy, 1 note written");
  });

  it("says Discarded, Brought back below and Undone in their own words", () => {
    expect(decidedHeadline(KINDS, "discarded", undefined, undefined)).toEqual({ mark: "✕", words: "Discarded" });
    expect(decidedHeadline(KINDS, "broughtBack", undefined, undefined)).toEqual({ mark: "", words: "Brought back below" });
    expect(decidedHeadline(KINDS, "undone", { ...accepted(null, undefined), standing: "undone" }, undefined)).toEqual({ mark: "", words: "Undone · ⇧⌘Z brings it back" });
    expect(decidedHeadline(KINDS, "undone", { ...accepted(null, undefined), standing: "gone" }, undefined)?.words).toBe("Undone");
  });

  it("says a set-aside card was set aside, and why", () => {
    expect(decidedHeadline(KINDS, "setAside", undefined, kept("handEdit"))).toEqual({ mark: "", words: "Set aside by an edit" });
    expect(decidedHeadline(KINDS, "setAside", undefined, kept("rejected"))?.words).toBe("Set aside · Rejected");
    expect(decidedHeadline(KINDS, "setAside", undefined, kept("replaced"))?.words).toBe("Set aside · Replaced by a newer proposal");
  });

  it("is none for a card still open", () => {
    expect(decidedHeadline(KINDS, "open", undefined, undefined)).toBeNull();
    expect(decidedHeadline(KINDS, "not-applied", undefined, undefined)).toBeNull();
  });
});

describe("an open card's headline", () => {
  it("says Claude is still writing, and how many variations are written so far once there are several", () => {
    expect(openHeadline(true, 1, true)).toBe("Writing…");
    expect(openHeadline(true, 2, true)).toBe("Writing… 2 variations so far");
  });

  it("says it is ready for you once Claude has finished", () => {
    expect(openHeadline(false, 1, true)).toBe("Ready for you");
    expect(openHeadline(false, 3, true)).toBe("Ready for you");
  });

  it("says it is still open, not ready, when the core could not apply it", () => {
    expect(openHeadline(false, 1, false)).toBe("Not applied: still open");
  });
});
