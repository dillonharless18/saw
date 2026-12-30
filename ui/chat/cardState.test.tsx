import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import type { ProposalView, SavedChatEntry, SetAsideView, TrackRow } from "../bridge";
import { KINDS_OF_CHANGE } from "../testing/fakeBridge";
import { EarlierConversation, type KeptFromEarlier } from "./EarlierConversation";
import { NO_ROWS_SEEN, NOT_KEPT, type AcceptedCard, type ClosedCard } from "./entries";
import { NO_ANSWERS, nothing, ProposalCard } from "./ProposalCard";

afterEach(cleanup);

const PLUCK: TrackRow[] = [
  {
    name: "Pluck",
    notes: 65,
    kinds: [
      { kind: "new", notes: 40 },
      { kind: "removed", notes: 25 },
    ],
    summary: "A plucked line.",
  },
];

const open = (variations = 1): ProposalView => ({
  id: 1,
  variations: Array.from({ length: variations }, (_, index) => ({ label: String(index + 1) })),
  pickedForAll: 0,
  tracks: [{ ...PLUCK[0], trackId: 2, picked: 0, leftOut: false, summary: "A plucked line." }],
  parts: [],
  hearing: "proposal",
  notApplied: null,
});

const acceptedBackground: AcceptedCard = { variation: "background", added: 40, standing: "latest", tracks: PLUCK };

const kept: SetAsideView = { ...open(), why: "handEdit", cantBringBack: null };

const CLOSED: Record<string, ClosedCard> = {
  discarded: { ...NOT_KEPT, seen: PLUCK },
  setAside: { kept, broughtBack: false, seen: PLUCK },
  broughtBack: { kept: undefined, broughtBack: true, seen: PLUCK },
};

const card = () => screen.getByRole("group", { name: "Proposed change" });

const fold = () => within(card()).getByRole("button", { expanded: false });

function renderDecided(accepted: AcceptedCard | undefined, closed: ClosedCard = NOT_KEPT) {
  render(<ProposalCard kinds={KINDS_OF_CHANGE} open={null} accepted={accepted} closed={closed} {...NO_ANSWERS} />);
  return userEvent.setup();
}

describe("an open card's headline", () => {
  it("says Claude is still writing, with a moving edge, and how many variations so far once there are several", () => {
    const { rerender } = render(<ProposalCard kinds={KINDS_OF_CHANGE} open={open(2)} accepted={undefined} stillWriting {...NO_ANSWERS} />);
    expect(within(card()).getByText("Writing… 2 variations so far")).toBeTruthy();
    expect(card().classList).toContain("is-writing");

    rerender(<ProposalCard kinds={KINDS_OF_CHANGE} open={open(2)} accepted={undefined} {...NO_ANSWERS} />);
    expect(within(card()).getByText("Ready for you")).toBeTruthy();
    expect(card().classList).not.toContain("is-writing");
  });

  it("is never folded: its tracks and answers stay in view", () => {
    render(<ProposalCard kinds={KINDS_OF_CHANGE} open={open()} accepted={undefined} {...NO_ANSWERS} />);
    expect(within(card()).getByText("Ready for you").closest("button")).toBeNull();
    expect(within(card()).getByRole("button", { name: "Accept" })).toBeTruthy();
    expect(within(card()).getByRole("list", { name: "Tracks" })).toBeTruthy();
  });
});

describe("a decided card", () => {
  it.each([
    ["accepted", acceptedBackground, NOT_KEPT, "Accepted: background · Pluck, 40 new, 25 removed"],
    ["discarded", undefined, CLOSED.discarded, "Discarded"],
    ["setAside", undefined, CLOSED.setAside, "Set aside by an edit"],
    ["broughtBack", undefined, CLOSED.broughtBack, "Brought back below"],
  ] as const)("when %s, is folded to a headline naming the outcome", (state, accepted, closed, words) => {
    renderDecided(accepted, closed);
    expect(card().classList).toContain(`is-${state}`);
    expect(fold().getAttribute("aria-expanded")).toBe("false");
    expect(within(card()).getByRole("button", { name: words })).toBe(fold());
    expect(within(card()).queryByRole("list", { name: "Tracks" })).toBeNull();
  });

  it("marks an accepted card with a tick and a discarded one with a cross, kept out of the name a screen reader reads", () => {
    renderDecided(acceptedBackground);
    expect(fold().textContent).toBe("✓Accepted: background · Pluck, 40 new, 25 removed");
    cleanup();
    renderDecided(undefined, CLOSED.discarded);
    expect(fold().textContent).toBe("✕Discarded");
    expect(within(fold()).getByText("✕").getAttribute("aria-hidden")).toBe("true");
  });

  it("opens its details by a click, and folds again", async () => {
    const user = renderDecided(acceptedBackground);
    await user.click(fold());

    const unfold = within(card()).getByRole("button", { expanded: true });
    expect(within(card()).getByRole("list", { name: "Tracks" })).toBeTruthy();
    expect(within(card()).getByText("⌘Z undoes it")).toBeTruthy();
    expect(document.getElementById(unfold.getAttribute("aria-controls")!)).toBeTruthy();

    await user.click(unfold);
    expect(within(card()).queryByRole("list", { name: "Tracks" })).toBeNull();
  });

  it("opens its details by the keyboard", async () => {
    const user = renderDecided(undefined, CLOSED.discarded);
    await user.tab();
    expect(document.activeElement).toBe(fold());
    await user.keyboard("{Enter}");

    expect(within(card()).getByRole("button", { name: "Discarded", expanded: true })).toBeTruthy();
    expect(within(card()).getByRole("list", { name: "Tracks" })).toBeTruthy();
  });

  it("says how to undo a card accepted in this session on its folded line, and says nothing of it on a card from an earlier chat", () => {
    renderDecided(acceptedBackground);
    expect(within(card()).getByText("⌘Z undoes it")).toBeTruthy();
    cleanup();
    render(<ProposalCard past kinds={KINDS_OF_CHANGE} open={null} accepted={acceptedBackground} {...NO_ANSWERS} />);
    expect(card().textContent).not.toContain("⌘Z");
  });

  it("says a card the core could not apply is still open, not ready", () => {
    cleanup();
    render(<ProposalCard kinds={KINDS_OF_CHANGE} open={{ ...open(), notApplied: "no note 4 in clip 2" }} accepted={undefined} {...NO_ANSWERS} />);
    expect(within(card()).getByText("Not applied: still open")).toBeTruthy();
    expect(within(card()).queryByText("Ready for you")).toBeNull();
  });

  it("keeps Bring back on a set-aside card's folded line", () => {
    renderDecided(undefined, CLOSED.setAside);
    expect(fold()).toBeTruthy();
    expect(within(card()).getByRole("button", { name: "Bring back" })).toBeTruthy();
  });
});

describe("a card saved in an earlier chat", () => {
  const NOTHING_KEPT: KeptFromEarlier = { setAside: [], broughtBack: new Set(), seen: NO_ROWS_SEEN, onBringBack: nothing };
  const earlier = (proposal: SavedChatEntry["proposal"]): SavedChatEntry[] => [{ from: "claude", text: "I wrote it.", proposal }];

  it.each([
    [{ outcome: "accepted", variation: "Busy", added: 3, undone: false }, "is-accepted", "Accepted: Busy, 3 notes written"],
    [{ outcome: "accepted", variation: null, added: 65, undone: false, tracks: PLUCK }, "is-accepted", "Accepted: Pluck, 40 new, 25 removed"],
    [{ outcome: "discarded" }, "is-discarded", "Discarded"],
  ] as const)("shows its state the same way as a card of this session", (proposal, state, words) => {
    render(<EarlierConversation earlier={earlier(proposal as SavedChatEntry["proposal"])} kinds={KINDS_OF_CHANGE} kept={NOTHING_KEPT} lyrics={[]} editing={{ onEdit: nothing, onKeep: nothing, onRemove: nothing, onUseLine: nothing, putOnNotes: async () => null, putWaits: false }} />);
    expect(card().classList).toContain(state);
    expect(within(card()).getByRole("button", { name: words, expanded: false })).toBeTruthy();
  });
});
