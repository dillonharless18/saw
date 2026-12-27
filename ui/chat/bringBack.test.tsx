import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ProjectView } from "../bridge";
import type { ToolCall } from "../model/provider";
import { answersOn, rowsOn, unfold } from "../testing/cardRows";
import { createFakeBridge, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { low, project, ref, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";
import { proposalBar } from "../testing/proposalBar";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BUSIER = "1.1.000 D3 1/8 v100\n1.1.480 F3 1/8 v90";
const write = (id: string, onTrack = "Synth"): ToolCall => ({
  id,
  name: "write_notes",
  input: { track: onTrack, start_bar: 1, end_bar: 1, notes: BUSIER, variation: "", extend: false, summary: "A test change." },
});
const transform: ToolCall = {
  id: "t1",
  name: "transform_notes",
  input: {
    target: "bars",
    track: "Synth",
    start_bar: 1,
    end_bar: 1,
    pitches: "",
    operations: [{ operation: "transpose", semitones: 2, step: "none", count: 0, velocity: 0, percent: 0 }],
    extend: false,
    summary: "A test change.",
  },
};
const bringBackCall = (proposal: number): ToolCall => ({
  id: "b1",
  name: "set_aside_proposals",
  input: { operation: "bring_back", proposal },
});

const proposes: Script[] = [asks(write("w1")), says("I doubled the rhythm in bar 1.")];
const proposesAgain: Script[] = [asks(write("w2")), says("Here is another go.")];

const withBass: ProjectView = { ...project, tracks: [track(1, "Synth"), track(2, "Bass")] };

async function renderApp(scripts: Script[] = proposes, opened: ProjectView = project) {
  const bridge = createFakeBridge(opened);
  bridge.nextProposal = {
    range: { startTick: 0, endTick: 3_840 },
    removed: [ref(low)],
    added: [
      { pitch: 50, startTick: 0, durationTicks: 480, velocity: 100, lyric: "" },
      { pitch: 53, startTick: 480, durationTicks: 480, velocity: 90, lyric: "" },
    ],
  };
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

async function ask(user: ReturnType<typeof userEvent.setup>, question: string, reply: string) {
  await user.click(await screen.findByLabelText("Ask Claude"));
  await user.keyboard(`${question}{Enter}`);
  await screen.findByText(reply);
}

const cards = () => screen.getAllByRole("group", { name: "Proposed change" });

const entryHolding = (card: HTMLElement) => card.closest("[data-entry]") as HTMLElement;

async function proposedAndRejected(user: ReturnType<typeof userEvent.setup>) {
  await ask(user, "make this busier", "I doubled the rhythm in bar 1.");
  const [card] = cards();
  await user.click(within(proposalBar()).getByRole("button", { name: "Reject" }));
  await within(card).findByText("Set aside · Rejected");
  return card;
}

describe("a set-aside proposal's card", () => {
  it("says it was rejected and offers Bring back", async () => {
    const { user } = await renderApp();

    const card = await proposedAndRejected(user);

    expect(within(card).getByRole("button", { name: "Bring back" })).toBeTruthy();
    expect(within(card).queryByRole("button", { name: "Accept" })).toBeNull();
    expect(within(card).queryByText("Discarded")).toBeNull();
  });

  it("brings it back as a live card at the foot of the chat, under a notice, and the old card reads Brought back below", async () => {
    const { bridge, user } = await renderApp();
    const old = await proposedAndRejected(user);

    await user.click(within(old).getByRole("button", { name: "Bring back" }));

    expect(bridge.bringBackCalls).toEqual([1]);
    expect(await within(old).findByText("Brought back below")).toBeTruthy();
    expect(answersOn(old)).toEqual([]);
    const live = cards().at(-1) as HTMLElement;
    expect(live).not.toBe(old);
    expect(within(proposalBar()).getByRole("button", { name: "Accept" })).toBeTruthy();
    const notice = entryHolding(live);
    expect(notice.textContent).toContain("Brought back a proposal from earlier.");
    const messages = notice.parentElement as HTMLElement;
    expect(messages.lastElementChild).toBe(notice);
  });

  it("keeps its rows once brought back, and the brought-back proposal's card shows them too", async () => {
    const { user } = await renderApp();
    const old = await proposedAndRejected(user);

    await user.click(within(old).getByRole("button", { name: "Bring back" }));
    await within(old).findByText("Brought back below");

    expect(rowsOn(unfold(old))).toEqual(["Synth: 3 notes · 2 new, 1 removed"]);
    expect(rowsOn(unfold(cards().at(-1) as HTMLElement))).toEqual(["Synth: 3 notes · 2 new, 1 removed"]);
  });

  it("brings back a proposal the keys then act on like any open one", async () => {
    const { bridge, user } = await renderApp();
    const old = await proposedAndRejected(user);
    await user.click(within(old).getByRole("button", { name: "Bring back" }));
    await within(old).findByText("Brought back below");

    fireEvent.keyDown(window, { key: "Enter" });

    await waitFor(() => expect(bridge.acceptCalls).toEqual([2]));
  });

  it("sets aside a proposal that is open when another is brought back, and its card offers Bring back too", async () => {
    const { user } = await renderApp([...proposes, ...proposesAgain]);
    await ask(user, "make this busier", "I doubled the rhythm in bar 1.");
    await ask(user, "try again", "Here is another go.");
    const [first, second] = cards();
    expect(within(first).getByText("Set aside · Replaced by a newer proposal")).toBeTruthy();

    await user.click(within(first).getByRole("button", { name: "Bring back" }));

    expect(await within(second).findByText("Set aside · Replaced by a newer proposal")).toBeTruthy();
    expect(within(second).getByRole("button", { name: "Bring back" })).toBeTruthy();
    expect(within(first).getByText("Brought back below")).toBeTruthy();
  });

  it("is left as it was when Bring back is refused, and the page says why", async () => {
    const { bridge, user } = await renderApp();
    const card = await proposedAndRejected(user);
    const before = card.textContent;
    bridge.refuseBringBack = { said: 'Can\'t bring back: the track "\\u003cBass\\u003e" is gone', shown: "Can't bring back: the track “<Bass>” is gone" };

    await user.click(within(card).getByRole("button", { name: "Bring back" }));

    expect((await screen.findByRole("alert")).textContent).toBe("Can't bring back: the track “<Bass>” is gone");
    expect(card.textContent).toBe(before);
    expect(within(card).getByRole("button", { name: "Bring back" })).toBeTruthy();
    expect(cards()).toHaveLength(1);
    expect(screen.queryByText("Brought back a proposal from earlier.")).toBeNull();
  });

  it("shows a row per track with its count and the total on its header, and keeps them when Bring back is refused", async () => {
    const twoTracks: Script[] = [asks(write("w1"), write("w2", "Bass")), says("I doubled both.")];
    const { bridge, user } = await renderApp(twoTracks, withBass);
    await ask(user, "make both busier", "I doubled both.");
    const [card] = cards();
    await user.click(within(proposalBar()).getByRole("button", { name: "Reject" }));
    await within(card).findByText("Set aside · Rejected");
    unfold(card);

    expect(within(card).getByText(/6 notes changed, on 2 tracks\./)).toBeTruthy();
    expect(rowsOn(card)).toEqual(["Synth: 3 notes · 2 new, 1 removed", "Bass: 3 notes · 2 new, 1 removed"]);

    const pastTheEnd = "Can't bring back: bars 9–12 are past the end of the project (8 bars)";
    bridge.refuseBringBack = { said: pastTheEnd, shown: pastTheEnd };
    await user.click(within(card).getByRole("button", { name: "Bring back" }));
    await screen.findByRole("alert");

    expect(within(card).getByText(/6 notes changed, on 2 tracks\./)).toBeTruthy();
    expect(rowsOn(card)).toEqual(["Synth: 3 notes · 2 new, 1 removed", "Bass: 3 notes · 2 new, 1 removed"]);
  });

  it("reads Discarded with no button once the core no longer keeps it", async () => {
    const { bridge, user } = await renderApp([...proposes, ...proposesAgain]);
    const first = await proposedAndRejected(user);
    bridge.setAside = [];

    await ask(user, "try again", "Here is another go.");

    expect(await within(first).findByText("Discarded")).toBeTruthy();
    expect(answersOn(first)).toEqual([]);
  });

  it("offers Bring back for a transform's proposal, and pressing it opens the proposal", async () => {
    const { bridge, user } = await renderApp([asks(transform), says("Up a tone.")]);
    await ask(user, "up a tone", "Up a tone.");
    const [old] = cards();
    await user.click(within(proposalBar()).getByRole("button", { name: "Reject" }));
    await within(old).findByText("Set aside · Rejected");

    await user.click(within(old).getByRole("button", { name: "Bring back" }));

    expect(bridge.bringBackCalls).toEqual([1]);
    expect(await within(old).findByText("Brought back below")).toBeTruthy();
    expect(within(proposalBar()).getByRole("button", { name: "Accept" })).toBeTruthy();
    expect(bridge.openProposal?.id).toBe(2);
  });
});

describe("a set-aside proposal that can't come back as the music is now", () => {
  const twelveBars: ProjectView = { ...withBass, lengthBars: 12, lengthTicks: 12 * 3_840 };
  const PAST_THE_END_BECAUSE = "bars 9–12 are past the end of the project (8 bars)";
  const PAST_THE_END = `Can't bring back: ${PAST_THE_END_BECAUSE}`;
  const twoTracks: Script[] = [asks(write("w1"), write("w2", "Bass")), says("I doubled both.")];

  async function rejectedThenShortened() {
    const app = await renderApp(twoTracks, twelveBars);
    app.bridge.cantBringBackBecause = (now) => (now.lengthBars < 12 ? PAST_THE_END_BECAUSE : null);
    await ask(app.user, "make both busier", "I doubled both.");
    const [card] = cards();
    await app.user.click(within(proposalBar()).getByRole("button", { name: "Reject" }));
    await within(card).findByText("Set aside · Rejected");
    expect(within(card).getByRole<HTMLButtonElement>("button", { name: "Bring back" }).disabled).toBe(false);

    app.bridge.respond = () => ({ project: { ...twelveBars, lengthBars: 8, lengthTicks: 8 * 3_840, doneSteps: [1] }, notes: [] });
    const bars = screen.getByLabelText("Bars");
    await app.user.clear(bars);
    await app.user.type(bars, "8{Enter}");
    await within(card).findByText(PAST_THE_END);
    return { ...app, card };
  }

  const bringBackOn = (card: HTMLElement) => within(card).getByRole<HTMLButtonElement>("button", { name: "Bring back" });

  it("has its Bring back disabled, described by the reason beside it", async () => {
    const { card } = await rejectedThenShortened();

    const button = bringBackOn(card);
    expect(button.disabled).toBe(true);
    expect(button.getAttribute("aria-describedby")).toBe(within(card).getByText(PAST_THE_END).id);
  });

  it("still shows its total and a row per track while disabled", async () => {
    const { card } = await rejectedThenShortened();
    unfold(card);

    expect(within(card).getByText(/6 notes changed, on 2 tracks\./)).toBeTruthy();
    expect(rowsOn(card)).toEqual(["Synth: 3 notes · 2 new, 1 removed", "Bass: 3 notes · 2 new, 1 removed"]);
    expect(within(card).getByText("Set aside · Rejected")).toBeTruthy();
  });

  it("is not asked to come back by a press on its disabled button", async () => {
    const { bridge, card, user } = await rejectedThenShortened();

    await user.click(bringBackOn(card));

    expect(bridge.bringBackCalls).toEqual([]);
  });

  it("offers Bring back again once the change is undone, and then brings it back", async () => {
    const { bridge, card, user } = await rejectedThenShortened();

    bridge.respondHistory = () => ({ project: { ...twelveBars, redoStep: 1 }, notes: [] });
    await user.click(screen.getByLabelText("Piano roll"));
    await user.keyboard("{Meta>}z{/Meta}");

    await waitFor(() => expect(bringBackOn(card).disabled).toBe(false));
    expect(within(card).queryByText(PAST_THE_END)).toBeNull();
    expect(bringBackOn(card).hasAttribute("aria-describedby")).toBe(false);
    await user.click(bringBackOn(card));
    expect(bridge.bringBackCalls).toEqual([1]);
  });
});

describe("Claude bringing a proposal back", () => {
  it("puts the live card under Claude's reply, as a write's is, and the old card reads Brought back below", async () => {
    const { bridge, user } = await renderApp([...proposes, asks(bringBackCall(1)), says("It's back.")]);
    const old = await proposedAndRejected(user);

    await ask(user, "bring back the first one", "It's back.");

    expect(bridge.bringBackCalls).toEqual([1]);
    const live = cards().at(-1) as HTMLElement;
    expect(entryHolding(live).textContent).toContain("It's back.");
    expect(within(proposalBar()).getByRole("button", { name: "Accept" })).toBeTruthy();
    expect(within(old).getByText("Brought back below")).toBeTruthy();
    expect(screen.queryByText("Brought back a proposal from earlier.")).toBeNull();
  });
});
