import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { ProposalView, TrackRow } from "../bridge";
import { ProposalBar } from "../pianoRoll/ProposalBar";
import { KINDS_OF_CHANGE } from "../testing/fakeBridge";
import { NO_ANSWERS, ProposalCard, type ProposalAnswers } from "./ProposalCard";

afterEach(cleanup);

const PLUCK = { name: "Pluck", notes: 3, kinds: [{ kind: "new", notes: 3 }], summary: "" } satisfies TrackRow;

const open = (variations = 1): ProposalView => ({
  id: 1,
  variations: Array.from({ length: variations }, (_, index) => ({ label: index === 0 ? "busy" : "sparse" })),
  pickedForAll: 0,
  tracks: [{ ...PLUCK, trackId: 2, picked: 0, leftOut: false }],
  parts: [],
  hearing: "proposal",
  notApplied: null,
});

const spyAnswers = (): ProposalAnswers => ({ onAccept: vi.fn(), onReject: vi.fn(), onHear: vi.fn(), onPick: vi.fn(), onLeaveOut: vi.fn() });

const card = () => screen.getByRole("group", { name: "Proposed change" });
const bar = () => screen.getByRole("region", { name: "Proposal" });

describe("an open card while the proposal is open in the piano roll", () => {
  it("is one line, with no answers of its own", () => {
    render(<ProposalCard kinds={KINDS_OF_CHANGE} open={open(2)} accepted={undefined} inRoll {...NO_ANSWERS} />);
    expect(within(card()).getByRole("button", { name: "Proposal open in the piano roll", expanded: false })).toBeTruthy();
    expect(within(card()).queryByRole("button", { name: "Accept" })).toBeNull();
    expect(within(card()).queryByRole("tablist")).toBeNull();
    expect(within(card()).queryByRole("list", { name: "Tracks" })).toBeNull();
  });

  it("unfolds to its tracks and per-track variations, still without Accept or Reject", async () => {
    const answers = spyAnswers();
    render(<ProposalCard kinds={KINDS_OF_CHANGE} open={open(2)} accepted={undefined} inRoll {...answers} />);
    const user = userEvent.setup();
    await user.click(within(card()).getByRole("button", { name: "Proposal open in the piano roll" }));
    expect(within(card()).getByRole("list", { name: "Tracks" })).toBeTruthy();
    await user.click(within(card()).getByRole("button", { name: "2 sparse" }));
    expect(answers.onPick).toHaveBeenCalledWith(2, 1);
    expect(within(card()).queryByRole("button", { name: "Accept" })).toBeNull();
  });

  it("shows in full again once decided", () => {
    render(
      <ProposalCard kinds={KINDS_OF_CHANGE} open={null} accepted={{ variation: "busy", added: 3, standing: "latest", tracks: [PLUCK] }} inRoll {...NO_ANSWERS} />,
    );
    expect(within(card()).getByText(/Accepted/)).toBeTruthy();
    expect(within(card()).queryByText("Proposal open in the piano roll")).toBeNull();
  });
});

describe("the proposal bar heading the piano roll", () => {
  it("answers as the card does: hear either side, pick a variation, accept, reject", async () => {
    const answers = spyAnswers();
    render(<ProposalBar open={open(2)} stillWriting={false} {...answers} />);
    const user = userEvent.setup();
    await user.click(within(bar()).getByRole("button", { name: "Original" }));
    expect(answers.onHear).toHaveBeenCalledWith("original");
    await user.click(within(bar()).getByRole("tab", { name: "2 sparse" }));
    expect(answers.onPick).toHaveBeenCalledWith(null, 1);
    await user.click(within(bar()).getByRole("button", { name: "Accept" }));
    expect(answers.onAccept).toHaveBeenCalled();
    await user.click(within(bar()).getByRole("button", { name: "Reject" }));
    expect(answers.onReject).toHaveBeenCalled();
  });

  it("names the keys that answer it, for those who cannot see the chat card's keys line", () => {
    render(<ProposalBar open={open(1)} stillWriting={false} {...NO_ANSWERS} />);
    expect(within(bar()).getByRole("button", { name: "Accept" }).getAttribute("aria-keyshortcuts")).toBe("Enter");
    expect(within(bar()).getByRole("button", { name: "Reject" }).getAttribute("aria-keyshortcuts")).toBe("Escape");
    expect(within(bar()).getByRole("button", { name: "Original" }).getAttribute("aria-keyshortcuts")).toBe("A");
  });

  it("shows no tabs for a single variation", () => {
    render(<ProposalBar open={open(1)} stillWriting={false} {...NO_ANSWERS} />);
    expect(within(bar()).queryByRole("tablist")).toBeNull();
    expect(within(bar()).getByText("Ready for you")).toBeTruthy();
  });

  it("holds Accept back while Claude is still writing, and says so", () => {
    render(<ProposalBar open={open(1)} stillWriting {...NO_ANSWERS} />);
    expect((within(bar()).getByRole("button", { name: "Accept" }) as HTMLButtonElement).disabled).toBe(true);
    expect(within(bar()).getByText("Writing…")).toBeTruthy();
  });
});
