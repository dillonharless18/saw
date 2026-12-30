import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import App from "../App";
import type { ProjectView, ProposalView } from "../bridge";
import type { ToolCall } from "../model/provider";
import { headlineOn } from "../testing/cardRows";
import { createFakeBridge, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says } from "../testing/scriptedProvider";
import { ProposalCard } from "./ProposalCard";
import { acceptWords, barsChoiceOf, barsOnOffer, type BarsChoice } from "./someBars";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = 3_840;
const cycleOver = (first: number, last: number): ProjectView => ({
  ...project,
  tracks: [...project.tracks, track(2, "Bass")],
  lengthBars: 8,
  lengthTicks: 8 * BAR,
  cycleRange: { startTick: (first - 1) * BAR, endTick: last * BAR },
});

const note = (startTick: number) => ({ pitch: 60, startTick, durationTicks: 480, velocity: 100, lyric: "" });
const OVER_FOUR_BARS = { range: { startTick: 0, endTick: 4 * BAR }, removed: [], added: [note(0), note(2 * BAR)] };

const writes: ToolCall = { id: "w1", name: "write_notes", input: { track: "Synth", start_bar: 1, end_bar: 4, notes: "", variation: "", extend: false, summary: "A test change." } };

async function renderApp(view: ProjectView, ...more: ToolCall[]) {
  const bridge = createFakeBridge(view);
  bridge.nextProposal = OVER_FOUR_BARS;
  const provider = createScriptedProvider(asks(writes), ...more.map((call) => asks(call)), says("Done."));
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  const user = userEvent.setup();
  await user.click(await screen.findByLabelText("Ask Claude"));
  await user.keyboard("write the synth{Enter}");
  await screen.findByText("Done.");
  return { bridge, user };
}

const card = () => screen.getAllByRole("group", { name: "Proposed change" }).at(-1)!;
const onPage = () => ({
  getByRole: (role: string, named: { name: string }) => screen.getAllByRole(role, named)[0],
  findByRole: async (role: string, named: { name: string }) => (await screen.findAllByRole(role, named))[0],
  getByText: (text: string) => screen.getAllByText(text)[0],
});

describe("accepting only some bars of a proposal", () => {
  it("offers the cycle's bars, and marking them makes Accept take just those", async () => {
    const { bridge, user } = await renderApp(cycleOver(2, 3));

    await user.click(onPage().getByRole("button", { name: "Only Bars 2–3" }));

    await waitFor(() => expect(onPage().getByRole("button", { name: "Accept Bars 2–3" })).toBeTruthy());
    expect(bridge.onlyBarsCalls).toEqual([[2, 3]]);
    expect(onPage().getByRole("group", { name: "Bars to accept" })).toBeTruthy();
    expect((onPage().getByRole("spinbutton", { name: "First bar" }) as HTMLInputElement).value).toBe("2");
    expect((onPage().getByRole("spinbutton", { name: "Last bar" }) as HTMLInputElement).value).toBe("3");
    expect(bridge.openProposal?.parts[0].added.map((each) => each.startTick)).toEqual([2 * BAR]);
  });

  it("keeps the card open after a piece, says which bars were accepted, and accepts the rest whole", async () => {
    const { bridge, user } = await renderApp(cycleOver(3, 4));
    await user.click(onPage().getByRole("button", { name: "Only Bars 3–4" }));
    await user.click(await onPage().findByRole("button", { name: "Accept Bars 3–4" }));

    await waitFor(() => expect(onPage().getByRole("status", { name: "" }).textContent).toBe("Bars 3–4 accepted · the rest stays open"));
    expect(onPage().getByRole("button", { name: "Accept" })).toBeTruthy();
    expect(bridge.openProposal?.parts[0].added.map((each) => each.startTick)).toEqual([0]);

    await user.click(onPage().getByRole("button", { name: "Accept" }));

    await waitFor(() => expect(headlineOn(card())).toMatch(/^Accepted/));
    expect(bridge.acceptCalls).toEqual([1, 1]);
  });

  it("puts the proposal back as it was when the piece is undone, and Redo takes the piece again", async () => {
    const { bridge, user } = await renderApp(cycleOver(3, 4));
    await user.click(onPage().getByRole("button", { name: "Only Bars 3–4" }));
    await user.click(await onPage().findByRole("button", { name: "Accept Bars 3–4" }));
    await waitFor(() => expect(screen.queryAllByText("Bars 3–4 accepted · the rest stays open").length).toBeGreaterThan(0));

    act(() => {
      fireEvent.keyDown(window, { key: "z", code: "KeyZ", metaKey: true });
    });

    await waitFor(() => expect(onPage().getByRole("button", { name: "Accept Bars 3–4" })).toBeTruthy());
    expect(screen.queryAllByText(/accepted · the rest stays open/)).toEqual([]);
    expect(bridge.openProposal?.parts[0].added.map((each) => each.startTick)).toEqual([2 * BAR]);

    act(() => {
      fireEvent.keyDown(window, { key: "Z", code: "KeyZ", metaKey: true, shiftKey: true });
    });

    await waitFor(() => expect(screen.queryAllByText("Bars 3–4 accepted · the rest stays open").length).toBeGreaterThan(0));
    expect(bridge.openProposal?.parts[0].added.map((each) => each.startTick)).toEqual([0]);
  });

  it("is reached by the keyboard: the button, then the bar fields, then Every Bar", async () => {
    const { bridge, user } = await renderApp(cycleOver(2, 3));
    act(() => onPage().getByRole("button", { name: "Only Bars 2–3" }).focus());
    await user.keyboard("{Enter}");
    const last = await onPage().findByRole("spinbutton", { name: "Last bar" });

    fireEvent.change(last, { target: { value: "4" } });
    await waitFor(() => expect(onPage().getByRole("button", { name: "Accept Bars 2–4" })).toBeTruthy());
    act(() => onPage().getByRole("button", { name: "Every Bar" }).focus());
    await user.keyboard("{Enter}");

    await waitFor(() => expect(onPage().getByRole("button", { name: "Accept" })).toBeTruthy());
    expect(bridge.onlyBarsCalls).toEqual([[2, 3], [2, 4], null]);
  });

  it("moves the other bar along when the first is typed past the last, or the last before the first", async () => {
    const { bridge, user } = await renderApp(cycleOver(2, 3));
    await user.click(onPage().getByRole("button", { name: "Only Bars 2–3" }));

    fireEvent.change(await onPage().findByRole("spinbutton", { name: "First bar" }), { target: { value: "5" } });
    await waitFor(() => expect(onPage().getByRole("button", { name: "Accept Bar 5" })).toBeTruthy());
    fireEvent.change(onPage().getByRole("spinbutton", { name: "Last bar" }), { target: { value: "1" } });

    await waitFor(() => expect(onPage().getByRole("button", { name: "Accept Bar 1" })).toBeTruthy());
    expect(bridge.onlyBarsCalls).toEqual([[2, 3], [5, 5], [1, 1]]);
  });

  it("lets Claude mark the bars by name", async () => {
    const { bridge } = await renderApp(cycleOver(1, 4), { id: "p1", name: "pick_variation", input: { track: "", variation: "only bars 3 to 4" } });

    expect(bridge.pickNamedCalls).toEqual([{ track: "", variation: "only bars 3 to 4" }]);
  });
});

describe("the bars on offer", () => {
  const open = (startTick: number, endTick: number): ProposalView => ({
    id: 1,
    variations: [{ label: "" }],
    pickedForAll: 0,
    tracks: [],
    parts: [{ trackId: 1, range: { startTick, endTick }, removed: [], added: [], clips: [] }],
    hearing: "proposal",
    notApplied: null,
  });
  const choice = (first: number, last: number): BarsChoice => barsChoiceOf(cycleOver(first, last))!;

  it("are the cycle's bars where it lies over the proposal", () => {
    expect(barsOnOffer(open(0, 8 * BAR), choice(3, 10))).toEqual([3, 8]);
  });

  it("are the proposal's first bar when the cycle misses it or covers all of it, so the fields can be reached", () => {
    expect(barsOnOffer(open(4 * BAR, 8 * BAR), choice(1, 2))).toEqual([5, 5]);
    expect(barsOnOffer(open(4 * BAR, 8 * BAR), choice(1, 16))).toEqual([5, 5]);
  });

  it("are none for a proposal of one bar", () => {
    expect(barsOnOffer(open(BAR, 2 * BAR), choice(1, 4))).toBeNull();
  });

  it("name Accept after the bars marked", () => {
    expect(acceptWords({ ...open(0, BAR), onlyBars: { startTick: BAR, endTick: 2 * BAR } }, choice(1, 2))).toBe("Accept Bar 2");
    expect(acceptWords(open(0, BAR), choice(1, 2))).toBe("Accept");
  });

  it("leave a card with no choice as it was", () => {
    const onAccept = vi.fn();
    render(<ProposalCard kinds={[]} open={open(0, 4 * BAR)} accepted={undefined} onAccept={onAccept} onReject={vi.fn()} onHear={vi.fn()} onPick={vi.fn()} onLeaveOut={vi.fn()} />);

    expect(screen.queryByRole("button", { name: /^Only/ })).toBeNull();
    expect(screen.getByRole("button", { name: "Accept" })).toBeTruthy();
  });
});
