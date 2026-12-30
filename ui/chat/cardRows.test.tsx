import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import type { KindOfChangeView, PickRow, ProposalView, SavedChatEntry, SetAsideView, TrackRow } from "../bridge";
import { KINDS_OF_CHANGE } from "../testing/fakeBridge";
import { EarlierConversation, sameKinds, type KeptFromEarlier } from "./EarlierConversation";
import { NO_ROWS_SEEN, notesChanged, rowsSeen, savedEntry, type AcceptedCard, type ClosedCard } from "./entries";
import { answersOn, headlineOn, unfold } from "../testing/cardRows";
import { kindsInWords, wordingOf } from "./cardWords";
import { NO_ANSWERS, nothing, ProposalCard } from "./ProposalCard";

afterEach(cleanup);

const NOTHING_KEPT: KeptFromEarlier = { setAside: [], broughtBack: new Set(), seen: NO_ROWS_SEEN, onBringBack: nothing };

const BUSY: TrackRow[] = [
  { name: "Bass", notes: 4, kinds: [{ kind: "moved", notes: 3 }, { kind: "louder", notes: 2 }], summary: "" },
  { name: "Drums", notes: 2, kinds: [{ kind: "pad", notes: 2 }], summary: "" },
];
const SPARSE: TrackRow[] = [{ name: "Bass", notes: 1, kinds: [{ kind: "removed", notes: 1 }], summary: "" }];

const BASS = 2;
const DRUMS = 3;
const picked = (row: TrackRow, trackId: number, index: number): PickRow => ({ ...row, trackId, picked: index, leftOut: false, summary: row.summary ?? "" });
const DRUMS_UNCHANGED: TrackRow = { name: "Drums", notes: 0, kinds: [] };
const PICKS: Record<string, { pickedForAll: number | null; tracks: PickRow[] }> = {
  busy: { pickedForAll: 0, tracks: [picked(BUSY[0], BASS, 0), picked(BUSY[1], DRUMS, 0)] },
  sparse: { pickedForAll: 1, tracks: [picked(SPARSE[0], BASS, 1), picked(DRUMS_UNCHANGED, DRUMS, 1)] },
  mixed: { pickedForAll: null, tracks: [picked(BUSY[0], BASS, 0), picked(DRUMS_UNCHANGED, DRUMS, 1)] },
};
const PICKED_BY_TAB = ["busy", "sparse"];

const offeringPicked = (picks: keyof typeof PICKS): ProposalView => ({
  id: 1,
  variations: [{ label: "Busy" }, { label: "Sparse" }],
  ...PICKS[picks],
  parts: [],
  hearing: "proposal",
  notApplied: null,
});

const offering = (tab: number): ProposalView => offeringPicked(PICKED_BY_TAB[tab]);

const keptPicked = (picks: keyof typeof PICKS): SetAsideView => {
  const { id, variations, pickedForAll, tracks } = offeringPicked(picks);
  return { id, why: "rejected", variations, pickedForAll, tracks, cantBringBack: null };
};

const keptOffering = (tab: number): SetAsideView => keptPicked(PICKED_BY_TAB[tab]);

const accepted = (standing: AcceptedCard["standing"], tracks: readonly TrackRow[] | undefined): AcceptedCard => ({
  variation: null,
  added: 6,
  standing,
  tracks,
});

const closed = (broughtBack: boolean, seen: readonly TrackRow[] | undefined): ClosedCard => ({ kept: undefined, broughtBack, seen });

function shown(card: Partial<Parameters<typeof ProposalCard>[0]>, kinds: readonly KindOfChangeView[] = KINDS_OF_CHANGE) {
  render(<ProposalCard kinds={kinds} open={null} accepted={undefined} {...NO_ANSWERS} {...card} />);
  return unfold(screen.getByRole("group", { name: "Proposed change" }));
}

const header = (card: HTMLElement) => [...card.querySelectorAll("p")].find((line) => line.querySelector("strong"))?.textContent;

const rows = (card: HTMLElement) => within(card).queryAllByRole("listitem").map((row) => (row.querySelector("span") ?? row).textContent);

const BUSY_ROWS = ["Bass: 4 notes · 3 moved, 2 harder", "Drums: 2 notes · 2 on another pad"];

describe("a proposal card's rows", () => {
  it("shows the total of notes changed on its header and a row per track, a note under two kinds counted once", () => {
    const card = shown({ open: offering(0) });

    expect(header(card)).toBe("Proposed change: 6 notes changed, on 2 tracks.");
    expect(rows(card)).toEqual(BUSY_ROWS);
  });

  it("shows the rows and total of the variation whose tab is chosen, a track it leaves alone as unchanged", () => {
    const card = shown({ open: offering(1) });

    expect(header(card)).toBe("Proposed change: 1 note changed.");
    expect(rows(card)).toEqual(["Bass: 1 note · 1 removed", "Drums: unchanged"]);
  });

  it("totals the parts picked track by track, counting only the tracks they change", () => {
    const card = shown({ open: offeringPicked("mixed") });

    expect(header(card)).toBe("Proposed change: 4 notes changed.");
    expect(rows(card)).toEqual([BUSY_ROWS[0], "Drums: unchanged"]);
  });

  it("shows a set-aside proposal picked track by track as picked by track, with the rows it changes", () => {
    const card = shown({ closed: { kept: keptPicked("mixed"), broughtBack: false, seen: undefined } });

    expect(header(card)).toBe("Proposed change: variations picked by track from 2, 4 notes changed.");
    expect(rows(card)).toEqual([BUSY_ROWS[0]]);
  });

  it("shows a set-aside proposal's chosen variation's rows", () => {
    const card = shown({ closed: { kept: keptOffering(1), broughtBack: false, seen: undefined } });

    expect(header(card)).toBe("Proposed change: variation “Sparse” of 2, 1 note changed.");
    expect(rows(card)).toEqual(["Bass: 1 note · 1 removed"]);
  });

  it("says a velocity change is harder or softer, the words Claude uses, never the fader's louder or quieter", () => {
    const velocity: TrackRow[] = [
      { name: "Bass", notes: 2, kinds: [{ kind: "louder", notes: 2 }], summary: "" },
      { name: "Drums", notes: 3, kinds: [{ kind: "quieter", notes: 3 }], summary: "" },
    ];
    const card = shown({ accepted: accepted("latest", velocity) });

    expect(rows(card)).toEqual(["Bass: 2 notes · 2 harder", "Drums: 3 notes · 3 softer"]);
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

  it("counts the variation kept, totalled over its tracks, not the notes written", () => {
    const sparse: TrackRow[] = [
      { name: "Pluck", notes: 65, kinds: [{ kind: "new", notes: 40 }, { kind: "removed", notes: 25 }], summary: "" },
      { name: "Bass", notes: 3, kinds: [{ kind: "removed", notes: 2 }, { kind: "moved", notes: 1 }], summary: "" },
    ];
    const card = shown({ accepted: { variation: "background", added: 40, standing: "latest", tracks: sparse } });

    expect(header(card)).toBe("Proposed change: 68 notes changed, on 2 tracks.");
    expect(rows(card)).toEqual(["Pluck: 65 notes · 40 new, 25 removed", "Bass: 3 notes · 2 removed, 1 moved"]);
    expect(headlineOn(card)).toBe("Accepted: background · 2 tracks, 40 new, 27 removed, 1 moved");
    expect(card.textContent).toContain("⌘Z undoes it");
  });

  it("keeps its rows once accepted, and once that is undone", () => {
    const acceptedCard = shown({ accepted: accepted("latest", BUSY) });
    expect(header(acceptedCard)).toBe("Proposed change: 6 notes changed, on 2 tracks.");
    expect(rows(acceptedCard)).toEqual(BUSY_ROWS);
    expect(headlineOn(acceptedCard)).toBe("Accepted: 2 tracks, 3 moved, 2 harder, 2 on another pad");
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

describe("picking a variation on a proposal card", () => {
  const picksOn = (card: HTMLElement, name: string) => within(card).getByRole("group", { name: `Variation for ${name}` });
  const pressed = (group: HTMLElement) =>
    within(group)
      .getAllByRole("button")
      .filter((button) => button.getAttribute("aria-pressed") === "true")
      .map((button) => button.textContent);

  it("gives each track's row a button per variation, labelled as the tabs are, the one picked for it pressed", () => {
    const card = shown({ open: offeringPicked("mixed") });

    expect(within(picksOn(card, "Bass")).getAllByRole("button").map((button) => button.textContent)).toEqual(["1 Busy", "2 Sparse"]);
    expect([pressed(picksOn(card, "Bass")), pressed(picksOn(card, "Drums"))]).toEqual([["1 Busy"], ["2 Sparse"]]);
  });

  it("picks for that track from a row, and for every track from a tab", async () => {
    const picks: [number | null, number][] = [];
    const card = shown({ open: offeringPicked("mixed"), onPick: (trackId, index) => picks.push([trackId, index]) });

    within(picksOn(card, "Drums")).getByRole("button", { name: "1 Busy" }).click();
    within(card).getByRole("tab", { name: "2 Sparse" }).click();

    expect(picks).toEqual([
      [DRUMS, 0],
      [null, 1],
    ]);
  });

  it("selects a tab only while every track takes that variation", () => {
    const selected = (card: HTMLElement) => within(card).getAllByRole("tab").map((tab) => tab.getAttribute("aria-selected"));

    expect(selected(shown({ open: offeringPicked("mixed") }))).toEqual(["false", "false"]);
    cleanup();
    expect(selected(shown({ open: offering(1) }))).toEqual(["false", "true"]);
  });

  it("has no buttons on its rows when it offers no variations", () => {
    const plain: ProposalView = { ...offering(0), variations: [{ label: "" }] };

    expect(within(shown({ open: plain })).queryAllByRole("group", { name: /^Variation for/ })).toEqual([]);
  });
});

describe("the rows last seen for each proposal", () => {
  it("are the open proposal's chosen variation's and each set-aside one's", () => {
    const seen = rowsSeen(NO_ROWS_SEEN, offering(0), [{ ...keptOffering(1), id: 2 }]);

    expect(seen.get(1)).toEqual(BUSY);
    expect(seen.get(2)).toEqual(SPARSE);
  });

  it("are the rows the picks change, without the picks", () => {
    expect(rowsSeen(NO_ROWS_SEEN, offeringPicked("mixed"), []).get(1)).toEqual([BUSY[0]]);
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

  const shownEarlier = (proposal: SavedChatEntry["proposal"], kept: KeptFromEarlier = NOTHING_KEPT) => {
    render(<EarlierConversation earlier={earlier(proposal)} kinds={KINDS_OF_CHANGE} kept={kept} lyrics={[]} editing={{ onEdit: nothing, onKeep: nothing, onRemove: nothing, onUseLine: nothing, putOnNotes: async () => null, putWaits: false }} />);
    return unfold(screen.getByRole("group", { name: "Proposed change" }));
  };

  it("are shown again when the conversation is opened", () => {
    const card = shownEarlier({ outcome: "accepted", variation: null, added: 6, undone: false, tracks: BUSY });

    expect(header(card)).toBe("Proposed change: 6 notes changed, on 2 tracks.");
    expect(rows(card)).toEqual(BUSY_ROWS);
  });

  it("are not in a version-1 file, whose card shows its total only", () => {
    const card = shownEarlier({ outcome: "accepted", variation: null, added: 2, undone: false });

    expect(header(card)).toBe("Proposed change");
    expect(rows(card)).toEqual([]);
    expect(card.textContent).toContain("Accepted: 2 notes written");
  });

  it("are shown on a set-aside card from an earlier session while its proposal is kept, which offers Bring back", () => {
    const broughtBack: number[] = [];
    const kept = { ...NOTHING_KEPT, setAside: [{ ...keptOffering(0), id: 7, why: "saved" as const }], onBringBack: (id: number) => broughtBack.push(id) };
    const card = shownEarlier({ outcome: "setaside", id: 7 }, kept);

    expect(rows(card)).toEqual(BUSY_ROWS);
    expect(card.textContent).toContain("Set aside when the project was closed");
    fireEvent.click(within(card).getByRole("button", { name: "Bring back" }));
    expect(broughtBack).toEqual([7]);
  });

  it("are not shown on a set-aside card whose proposal is no longer kept, which reads Discarded", () => {
    const card = shownEarlier({ outcome: "setaside", id: 7 });

    expect(header(card)).toBe("Proposed change");
    expect(rows(card)).toEqual([]);
    expect(headlineOn(card)).toBe("Discarded");
    expect(answersOn(card)).toEqual([]);
  });

  it("are drawn again only when the list of kinds says something new", () => {
    expect(sameKinds(KINDS_OF_CHANGE, structuredClone(KINDS_OF_CHANGE))).toBe(true);
    expect(sameKinds(KINDS_OF_CHANGE, [{ kind: "new", wording: "fresh" }, ...KINDS_OF_CHANGE.slice(1)])).toBe(false);
    expect(sameKinds(KINDS_OF_CHANGE, KINDS_OF_CHANGE.slice(1))).toBe(false);
  });
});
