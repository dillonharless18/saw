import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import type { KindOfChangeView, ProposalView, SavedChatEntry, SetAsideView, TrackRow } from "../bridge";
import { KINDS_OF_CHANGE } from "../testing/fakeBridge";
import { EarlierConversation, sameKinds } from "./EarlierConversation";
import { NO_ROWS_SEEN, notesChanged, rowsSeen, savedEntry, type AcceptedCard, type ClosedCard } from "./entries";
import { kindsInWords, NO_ANSWERS, ProposalCard, wordingOf } from "./ProposalCard";

afterEach(cleanup);

const BUSY: TrackRow[] = [
  { name: "Bass", notes: 4, kinds: [{ kind: "moved", notes: 3 }, { kind: "louder", notes: 2 }] },
  { name: "Drums", notes: 2, kinds: [{ kind: "pad", notes: 2 }] },
];
const SPARSE: TrackRow[] = [{ name: "Bass", notes: 1, kinds: [{ kind: "removed", notes: 1 }] }];

const offering = (selected: number): ProposalView => ({
  id: 1,
  variations: [
    { label: "Busy", tracks: BUSY },
    { label: "Sparse", tracks: SPARSE },
  ],
  selected,
  parts: [],
  hearing: "proposal",
  notApplied: null,
});

const keptOffering = (selected: number): SetAsideView => ({
  id: 1,
  why: "rejected",
  selected,
  variations: offering(selected).variations,
  cantBringBack: null,
});

const accepted = (standing: AcceptedCard["standing"], tracks: readonly TrackRow[] | undefined): AcceptedCard => ({
  variation: null,
  added: 6,
  standing,
  tracks,
});

const closed = (broughtBack: boolean, seen: readonly TrackRow[] | undefined): ClosedCard => ({ kept: undefined, broughtBack, seen });

function shown(card: Partial<Parameters<typeof ProposalCard>[0]>, kinds: readonly KindOfChangeView[] = KINDS_OF_CHANGE) {
  render(<ProposalCard kinds={kinds} open={null} accepted={undefined} {...NO_ANSWERS} {...card} />);
  return screen.getByRole("group", { name: "Proposed change" });
}

const header = (card: HTMLElement) => card.querySelector("p")?.textContent;

const rows = (card: HTMLElement) => within(card).queryAllByRole("listitem").map((row) => row.textContent);

const BUSY_ROWS = ["Bass: 4 notes · 3 moved, 2 louder", "Drums: 2 notes · 2 on another pad"];

describe("a proposal card's rows", () => {
  it("shows the total of notes changed on its header and a row per track, a note under two kinds counted once", () => {
    const card = shown({ open: offering(0) });

    expect(header(card)).toBe("Proposed change: 6 notes changed, on 2 tracks.");
    expect(rows(card)).toEqual(BUSY_ROWS);
  });

  it("shows the rows and total of the variation whose tab is chosen", () => {
    const card = shown({ open: offering(1) });

    expect(header(card)).toBe("Proposed change: 1 note changed.");
    expect(rows(card)).toEqual(["Bass: 1 note · 1 removed"]);
  });

  it("shows a set-aside proposal's chosen variation's rows", () => {
    const card = shown({ closed: { kept: keptOffering(1), broughtBack: false, seen: undefined } });

    expect(header(card)).toBe("Proposed change: variation “Sparse” of 2, 1 note changed.");
    expect(rows(card)).toEqual(["Bass: 1 note · 1 removed"]);
  });

  it("words each kind as the core's list says, so the card words no kind of its own", () => {
    const card = shown({ open: offering(0) }, [
      { kind: "moved", wording: "shifted" },
      { kind: "louder", wording: "harder" },
      { kind: "pad", wording: "on a new pad" },
    ]);

    expect(rows(card)).toEqual(["Bass: 4 notes · 3 shifted, 2 harder", "Drums: 2 notes · 2 on a new pad"]);
  });

  it("shows a kind it has no wording for by its name, as a file from a newer SAW may hold", () => {
    expect(wordingOf(KINDS_OF_CHANGE, "sideways")).toBe("sideways");
    expect(kindsInWords(KINDS_OF_CHANGE, [{ kind: "sideways", notes: 2 }, { kind: "new", notes: 1 }])).toBe("2 sideways, 1 new");
  });

  it("keeps its rows once accepted, and once that is undone", () => {
    const acceptedCard = shown({ accepted: accepted("latest", BUSY) });
    expect(header(acceptedCard)).toBe("Proposed change: 6 notes changed, on 2 tracks.");
    expect(rows(acceptedCard)).toEqual(BUSY_ROWS);
    expect(acceptedCard.textContent).toContain("Accepted: 6 notes written");
    cleanup();

    const undoneCard = shown({ accepted: accepted("gone", BUSY) });
    expect(rows(undoneCard)).toEqual(BUSY_ROWS);
    expect(undoneCard.textContent).toContain("Undone");
  });

  it("keeps the rows last seen once brought back or discarded", () => {
    const broughtBack = shown({ closed: closed(true, BUSY) });
    expect(rows(broughtBack)).toEqual(BUSY_ROWS);
    expect(broughtBack.textContent).toContain("Brought back below");
    cleanup();

    const discarded = shown({ closed: closed(false, SPARSE) });
    expect(rows(discarded)).toEqual(["Bass: 1 note · 1 removed"]);
    expect(discarded.textContent).toContain("Discarded");
  });

  it("shows no total when it has no rows to count from", () => {
    const card = shown({ closed: closed(false, undefined) });

    expect(header(card)).toBe("Proposed change");
    expect(rows(card)).toEqual([]);
  });

  it("counts a total over its rows", () => {
    expect(notesChanged(BUSY)).toBe(6);
    expect(notesChanged([])).toBe(0);
  });
});

describe("the rows last seen for each proposal", () => {
  it("are the open proposal's chosen variation's and each set-aside one's", () => {
    const seen = rowsSeen(NO_ROWS_SEEN, offering(0), [{ ...keptOffering(1), id: 2 }]);

    expect(seen.get(1)).toEqual(BUSY);
    expect(seen.get(2)).toEqual(SPARSE);
  });

  it("follow the chosen tab, and stay once the proposal is no longer shown", () => {
    const first = rowsSeen(NO_ROWS_SEEN, offering(0), []);
    const second = rowsSeen(first, offering(1), []);

    expect(second.get(1)).toEqual(SPARSE);
    expect(rowsSeen(second, null, []).get(1)).toEqual(SPARSE);
  });

  it("are the same map while nothing shown has changed, so the panel is not drawn again for nothing", () => {
    const seen = rowsSeen(NO_ROWS_SEEN, offering(0), []);

    expect(rowsSeen(seen, structuredClone(offering(0)), [])).toBe(seen);
  });
});

describe("a saved card's rows", () => {
  const claude = { id: 1, from: "claude" as const, text: "Done.", proposal: { id: 7 } };

  it("are saved with an accepted proposal", () => {
    const saved = savedEntry(claude, [{ id: 7, variation: null, added: 6, step: 1, tracks: BUSY }], [1]);

    expect(saved.proposal).toEqual({ outcome: "accepted", variation: null, added: 6, undone: false, tracks: BUSY });
  });

  const earlier = (proposal: SavedChatEntry["proposal"]): SavedChatEntry[] => [{ from: "claude", text: "Done.", proposal }];

  it("are shown again when the conversation is opened", () => {
    render(<EarlierConversation earlier={earlier({ outcome: "accepted", variation: null, added: 6, undone: false, tracks: BUSY })} kinds={KINDS_OF_CHANGE} />);
    const card = screen.getByRole("group", { name: "Proposed change" });

    expect(header(card)).toBe("Proposed change: 6 notes changed, on 2 tracks.");
    expect(rows(card)).toEqual(BUSY_ROWS);
  });

  it("are not in a version-1 file, whose card shows its total only", () => {
    render(<EarlierConversation earlier={earlier({ outcome: "accepted", variation: null, added: 2, undone: false })} kinds={KINDS_OF_CHANGE} />);
    const card = screen.getByRole("group", { name: "Proposed change" });

    expect(header(card)).toBe("Proposed change");
    expect(rows(card)).toEqual([]);
    expect(card.textContent).toContain("Accepted: 2 notes written");
  });

  it("are drawn again only when the list of kinds says something new", () => {
    expect(sameKinds(KINDS_OF_CHANGE, structuredClone(KINDS_OF_CHANGE))).toBe(true);
    expect(sameKinds(KINDS_OF_CHANGE, [{ kind: "new", wording: "fresh" }, ...KINDS_OF_CHANGE.slice(1)])).toBe(false);
    expect(sameKinds(KINDS_OF_CHANGE, KINDS_OF_CHANGE.slice(1))).toBe(false);
  });
});
