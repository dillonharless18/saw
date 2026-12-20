import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ModelEvent, ModelProvider, ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { answersOn, rowsOn, unfold } from "../testing/cardRows";
import { createFakeBridge } from "../testing/fakeBridge";
import { answerDiscardPrompt } from "../testing/discardPrompt";
import { renderLoaded } from "../testing/renderLoaded";
import { addNoteByHand, click, GUTTER, low, onLow, pressKey, project, ref, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, toolNamesOffered, TOOLS_OFFERED_IN_ORDER, turn, type Script } from "../testing/scriptedProvider";
import { proposalBar } from "../testing/proposalBar";
import { SYSTEM_PROMPT } from "./systemPrompt";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BUSIER = "1.1.000 D3 1/8 v100\n1.1.480 F3 1/8 v90";
const writeCall: ToolCall = {
  id: "w1",
  name: "write_notes",
  input: { track: "Synth", start_bar: 1, end_bar: 1, notes: BUSIER, summary: "A test change." },
};
const proposes: Script[] = [asks(writeCall), says("I doubled the rhythm in bar 1.")];

const busierInTheCoreLowGoesAndTwoEighthsComeIn = () => ({
  range: { startTick: 0, endTick: 3_840 },
  removed: [ref(low)],
  added: [
    { pitch: 50, startTick: 0, durationTicks: 480, velocity: 100, lyric: "" },
    { pitch: 53, startTick: 480, durationTicks: 480, velocity: 90, lyric: "" },
  ],
});

async function renderApp(scripts: Script[] = proposes, scripted?: ModelProvider) {
  const bridge = createFakeBridge(project);
  bridge.nextProposal = busierInTheCoreLowGoesAndTwoEighthsComeIn();
  const provider = createScriptedProvider(...scripts);
  const canvas = await renderLoaded(<App bridge={bridge} createProvider={() => scripted ?? provider} />);
  return { bridge, provider, canvas, user: userEvent.setup() };
}

function theCoreRefusesTheAccept(bridge: ReturnType<typeof createFakeBridge>, reason: string) {
  bridge.refuseAccept = reason;
  bridge.getProject = async () => ({ ...project, proposal: bridge.openProposal });
}

const variationsPicked = (bridge: ReturnType<typeof createFakeBridge>) => bridge.pickCalls.map((pick) => pick.index);

const chatBox = () => screen.findByLabelText("Ask Claude") as Promise<HTMLTextAreaElement>;

async function askForEdit(user: ReturnType<typeof userEvent.setup>) {
  await askClaude(user, "make this busier", "I doubled the rhythm in bar 1.");
  return unfold(screen.getByRole("group", { name: "Proposed change" }));
}

describe("an edit Claude makes", () => {
  it("arrives as a proposal card under the reply that produced it, with the music unchanged and Claude told it was only proposed", async () => {
    const { bridge, provider, user } = await renderApp();

    const card = await askForEdit(user);

    expect(bridge.writeCalls).toEqual([
      { track: "Synth", startBar: 1, endBar: 1, notes: BUSIER, variation: null, into: null, summary: "A test change." },
    ]);
    expect(toolNamesOffered(provider.requests[0])).toEqual(TOOLS_OFFERED_IN_ORDER);
    const toolResultsClaudeIsGiven = provider.requests[1].messages.at(-1);
    expect(toolResultsClaudeIsGiven).toEqual({
      role: "toolResults",
      results: [{ callId: "w1", content: "Proposed 2 notes.", isError: false }],
    });
    expect(within(card).getByText(/3 notes changed\./)).toBeTruthy();
    expect(rowsOn(card)).toEqual(["Synth: 3 notes · 2 new, 1 removed"]);
    expect(within(proposalBar()).getByRole("button", { name: "Accept" })).toBeTruthy();
    expect(within(proposalBar()).getByRole("button", { name: "Reject" })).toBeTruthy();
    const replyHoldingTheCard = card.closest("[data-entry]");
    expect(replyHoldingTheCard?.textContent).toContain("I doubled the rhythm in bar 1.");
    expect(bridge.acceptCalls).toEqual([]);
    expect(bridge.commands).toEqual([]);
  });

  it("is applied by the card's Accept button, once", async () => {
    const { bridge, user } = await renderApp();
    const card = await askForEdit(user);

    await user.click(within(proposalBar()).getByRole("button", { name: "Accept" }));

    expect(bridge.acceptCalls).toEqual([1]);
    expect(await within(card).findByText(/Accepted/)).toBeTruthy();
    expect(answersOn(card)).toEqual([]);
    expect(bridge.rejectCalls).toBe(0);
  });

  it("keeps its total and rows once accepted", async () => {
    const { user } = await renderApp();
    const card = await askForEdit(user);

    await user.click(within(proposalBar()).getByRole("button", { name: "Accept" }));
    await within(card).findByText(/Accepted/);
    unfold(card);

    expect(within(card).getByText(/3 notes changed\./)).toBeTruthy();
    expect(rowsOn(card)).toEqual(["Synth: 3 notes · 2 new, 1 removed"]);
  });

  it("stays open when the core cannot apply it, and its card says so and why, with its count and its answers", async () => {
    const { bridge, user } = await renderApp();
    const card = await askForEdit(user);
    theCoreRefusesTheAccept(bridge, "no note 4 in clip 2");

    await user.click(within(proposalBar()).getByRole("button", { name: "Accept" }));

    expect(bridge.acceptCalls).toEqual([1]);
    expect((await within(proposalBar()).findByRole("alert")).textContent).toBe("Could not be applied: no note 4 in clip 2");
    expect(screen.getAllByRole("alert")).toHaveLength(1);
    expect(card.className).toContain("is-not-applied");
    expect(within(card).getByText(/3 notes changed\./)).toBeTruthy();
    expect(rowsOn(card)).toEqual(["Synth: 3 notes · 2 new, 1 removed"]);
    expect(within(proposalBar()).getByRole("button", { name: "Accept" })).toBeTruthy();
    expect(within(proposalBar()).getByRole("button", { name: "Reject" })).toBeTruthy();
    expect(within(card).queryByText(/Accepted/)).toBeNull();
  });

  it("closes as accepted when Accept is tried again once the core can apply it", async () => {
    const { bridge, user } = await renderApp();
    const card = await askForEdit(user);
    theCoreRefusesTheAccept(bridge, "no note 4 in clip 2");
    await user.click(within(proposalBar()).getByRole("button", { name: "Accept" }));
    await within(proposalBar()).findByRole("alert");
    bridge.refuseAccept = null;

    await user.click(within(proposalBar()).getByRole("button", { name: "Accept" }));

    expect(bridge.acceptCalls).toEqual([1, 1]);
    expect(await within(card).findByText(/Accepted/)).toBeTruthy();
    expect(within(card).queryByText(/Could not be applied/)).toBeNull();
    expect(answersOn(card)).toEqual([]);
  });

  it("that could not be applied is explained to Claude, who is told it is still open and how to offer it again", () => {
    expect(SYSTEM_PROMPT).toContain(
      "The block also says when the user tried to accept the open change and it could not be applied, with the app's reason: the proposal is still open and the music is unchanged.",
    );
    expect(SYSTEM_PROMPT).toContain("propose it again against the notes as they are now, which sets the open one aside");
  });

  it("is summed up by Claude from the counts its card shows", () => {
    expect(SYSTEM_PROMPT).toContain("of bringing a proposal back and of pick_variation, ends with what the user's card shows");
    expect(SYSTEM_PROMPT).toContain("use those counts, so your words match the card");
  });

  it("tells Claude the user can pick a variation for each track, and to pick one only when asked, with pick_variation", () => {
    expect(SYSTEM_PROMPT).toContain("picks one for every track, or a different one for each track");
    expect(SYSTEM_PROMPT).toContain("when they ask you to pick (\"take the bass from the second one\"), use the pick_variation tool");
  });

  it("is set aside by the card's Reject button", async () => {
    const { bridge, user } = await renderApp();
    const card = await askForEdit(user);

    await user.click(within(proposalBar()).getByRole("button", { name: "Reject" }));

    expect(bridge.rejectCalls).toBe(1);
    expect(await within(card).findByText("Set aside · Rejected")).toBeTruthy();
    expect(answersOn(card).map((button) => button.textContent)).toEqual(["Bring back"]);
    expect(bridge.acceptCalls).toEqual([]);
  });

  it("tells Claude why notes could not be written, and shows no card", async () => {
    const { bridge, provider, user } = await renderApp([asks(writeCall), says("I could not write that.")]);
    bridge.refuseWrite = "line 1: pitch `H4` is not a note name";

    await user.click(await chatBox());
    await user.keyboard("make this busier{Enter}");
    await screen.findByText("I could not write that.");

    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [{ callId: "w1", content: "line 1: pitch `H4` is not a note name", isError: true }],
    });
    expect(screen.queryByRole("group", { name: "Proposed change" })).toBeNull();
  });
});

describe("accepting and rejecting from the keyboard", () => {
  it("accepts on Enter, sending nothing to Claude, and rejects on Escape from the empty chat box", async () => {
    const first = await renderApp();
    const card = await askForEdit(first.user);
    expect(document.activeElement).toBe(await chatBox());

    await first.user.keyboard("{Enter}");

    expect(first.bridge.acceptCalls).toEqual([1]);
    expect(await within(card).findByText(/Accepted/)).toBeTruthy();
    expect(first.provider.requests).toHaveLength(2);
    cleanup();

    const second = await renderApp();
    const secondCard = await askForEdit(second.user);
    await second.user.keyboard("{Escape}");
    expect(second.bridge.rejectCalls).toBe(1);
    expect(await within(secondCard).findByText("Set aside · Rejected")).toBeTruthy();
  });

  it("still sends on Enter when there is text in the chat box", async () => {
    const { bridge, provider, user } = await renderApp([...proposes, says("Sure.")]);
    await askForEdit(user);

    await user.keyboard("and louder{Enter}");

    expect(await screen.findByText("Sure.")).toBeTruthy();
    expect(bridge.acceptCalls).toEqual([]);
    expect(provider.requests).toHaveLength(3);
  });

  it("accepts on Enter and rejects on Escape from the piano roll", async () => {
    const first = await renderApp();
    await askForEdit(first.user);
    (document.activeElement as HTMLElement).blur();

    fireEvent.keyDown(window, { key: "Enter" });
    await waitFor(() => expect(first.bridge.acceptCalls).toEqual([1]));
    cleanup();

    const second = await renderApp();
    await askForEdit(second.user);
    (document.activeElement as HTMLElement).blur();
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => expect(second.bridge.rejectCalls).toBe(1));
    expect(second.bridge.acceptCalls).toEqual([]);
  });

  it("turns the pencil off on the first Escape and leaves the proposal open, then rejects it on the second", async () => {
    const { bridge, user } = await renderApp();
    await askForEdit(user);
    (document.activeElement as HTMLElement).blur();
    await pressKey("p");
    const pencil = screen.getByRole("button", { name: "Pencil" });
    expect(pencil.getAttribute("aria-pressed")).toBe("true");

    await pressKey("Escape");

    expect(pencil.getAttribute("aria-pressed")).toBe("false");
    expect(bridge.rejectCalls).toBe(0);
    expect(within(proposalBar()).getByRole("button", { name: "Accept" })).toBeTruthy();

    await pressKey("Escape");

    await waitFor(() => expect(bridge.rejectCalls).toBe(1));
  });

  it("does nothing on Enter when no proposal is open", async () => {
    const { bridge } = await renderApp([]);
    fireEvent.keyDown(window, { key: "Enter" });
    await act(async () => {});
    expect(bridge.acceptCalls).toEqual([]);
    expect(bridge.rejectCalls).toBe(0);
  });
});

describe("the proposal lens", () => {
  const lens = () => screen.queryByRole("region", { name: "Proposal" });

  it("heads the piano roll with a bar while the proposal is open, and the card in the chat shrinks to one line", async () => {
    const { user } = await renderApp();
    expect(lens()).toBeNull();

    await askClaude(user, "make this busier", "I doubled the rhythm in bar 1.");

    const card = screen.getByRole("group", { name: "Proposed change" });
    expect(within(card).getByRole("button", { name: "Proposal open in the piano roll", expanded: false })).toBeTruthy();
    expect(answersOn(card)).toEqual([]);
    expect(lens()?.parentElement?.firstElementChild).toBe(lens());
    expect(lens()?.nextElementSibling?.querySelector("canvas[aria-label='Piano roll']")).toBeTruthy();
  });

  it("goes once the proposal is decided, and the card shows in full again", async () => {
    const { bridge, user } = await renderApp();
    await askClaude(user, "make this busier", "I doubled the rhythm in bar 1.");

    await user.click(within(proposalBar()).getByRole("button", { name: "Reject" }));

    await waitFor(() => expect(lens()).toBeNull());
    expect(bridge.rejectCalls).toBe(1);
    const card = screen.getByRole("group", { name: "Proposed change" });
    expect(within(card).queryByText("Proposal open in the piano roll")).toBeNull();
    expect(within(card).getByText(/Set aside/)).toBeTruthy();
  });
});

describe("hearing the original or the proposal", () => {
  const hearing = () => screen.getByRole("status", { name: "Now hearing" }).textContent;

  it("says the proposal is playing when one arrives", async () => {
    const { user } = await renderApp();
    expect(screen.queryByRole("status", { name: "Now hearing" })).toBeNull();

    await askForEdit(user);

    expect(hearing()).toMatch(/proposal/i);
    expect(within(proposalBar()).getByRole("button", { name: "Proposal" }).getAttribute("aria-pressed")).toBe("true");
    expect(within(proposalBar()).getByRole("button", { name: "Original" }).getAttribute("aria-pressed")).toBe("false");
  });

  it("flips on the A key from the piano roll, and back again, deciding and editing nothing", async () => {
    const { bridge, user } = await renderApp();
    await askForEdit(user);
    (document.activeElement as HTMLElement).blur();

    fireEvent.keyDown(window, { key: "a" });
    await waitFor(() => expect(hearing()).toMatch(/original/i));
    expect(within(proposalBar()).getByRole("button", { name: "Original" }).getAttribute("aria-pressed")).toBe("true");

    fireEvent.keyDown(window, { key: "A" });
    await waitFor(() => expect(hearing()).toMatch(/proposal/i));

    expect(bridge.hearCalls).toEqual(["original", "proposal"]);
    expect(bridge.acceptCalls).toEqual([]);
    expect(bridge.rejectCalls).toBe(0);
    expect(bridge.commands).toEqual([]);
    expect(within(proposalBar()).getByRole("button", { name: "Accept" })).toBeTruthy();
  });

  it("flips from the bar, and only when picking the side not already playing, so a double click cannot flip back", async () => {
    const { bridge, user } = await renderApp();
    await askForEdit(user);

    const proposalAlreadyPlaying = within(proposalBar()).getByRole("button", { name: "Proposal" });
    await user.click(proposalAlreadyPlaying);
    expect(bridge.hearCalls).toEqual([]);

    await user.dblClick(within(proposalBar()).getByRole("button", { name: "Original" }));
    await waitFor(() => expect(hearing()).toMatch(/original/i));
    expect(new Set(bridge.hearCalls)).toEqual(new Set(["original"]));
  });

  it("types an a in the chat box instead of flipping", async () => {
    const { bridge, user } = await renderApp();
    await askForEdit(user);

    await user.keyboard("a bit calmer");

    expect((await chatBox()).value).toBe("a bit calmer");
    expect(bridge.hearCalls).toEqual([]);
  });

  it("leaves A alone with a modifier, on a held key, and when no proposal is open", async () => {
    const { bridge, user } = await renderApp();
    fireEvent.keyDown(window, { key: "a" });
    await askForEdit(user);
    (document.activeElement as HTMLElement).blur();

    fireEvent.keyDown(window, { key: "a", metaKey: true });
    fireEvent.keyDown(window, { key: "a", repeat: true });
    await act(async () => {});

    expect(bridge.hearCalls).toEqual([]);
  });

  it("says when playback is stopped, since a flip is then silent", async () => {
    const { user } = await renderApp();
    await askForEdit(user);
    expect(hearing()).toMatch(/Stopped on the proposal.*Space plays/);

    (document.activeElement as HTMLElement).blur();
    fireEvent.keyDown(window, { code: "Space", key: " " });

    await waitFor(() => expect(hearing()).toMatch(/^Hearing the proposal/));
  });

  it("stops saying what is playing once the proposal is accepted or rejected", async () => {
    const { user } = await renderApp();
    const card = await askForEdit(user);

    await user.click(within(proposalBar()).getByRole("button", { name: "Reject" }));

    await waitFor(() => expect(screen.queryByRole("status", { name: "Now hearing" })).toBeNull());
    expect(within(card).queryByRole("button", { name: "Original" })).toBeNull();
  });
});

describe("variations", () => {
  const variation = (id: string, label: string): ToolCall => ({
    id,
    name: "write_notes",
    input: { track: "Synth", start_bar: 1, end_bar: 1, notes: BUSIER, variation: label, summary: "A test change." },
  });
  const threeVariations: Script[] = [
    asks(variation("v1", "busy"), variation("v2", "sparse"), variation("v3", "high")),
    says("Here are three takes."),
  ];

  async function askForVariations(user: ReturnType<typeof userEvent.setup>) {
    await askClaude(user, "give me 3 variations", "Here are three takes.");
    return screen.getByRole("group", { name: "Proposed change" });
  }

  const tabs = () => within(proposalBar()).getAllByRole("tab");
  const selectedTab = () =>
    tabs().find((tab) => tab.getAttribute("aria-selected") === "true")?.textContent;

  it("collects the alternatives Claude writes for one request into one proposal with a tab each", async () => {
    const { bridge, user } = await renderApp(threeVariations);

    await askForVariations(user);

    expect(bridge.writeCalls.map((w) => [w.variation, w.into])).toEqual([
      ["busy", null],
      ["sparse", 1],
      ["high", 1],
    ]);
    expect(screen.getAllByRole("group", { name: "Proposed change" })).toHaveLength(1);
    expect(tabs().map((tab) => tab.textContent)).toEqual(["1 busy", "2 sparse", "3 high"]);
    expect(selectedTab()).toBe("1 busy");
    expect(bridge.acceptCalls).toEqual([]);
  });

  it("switches variation on the number keys and on a tab, without deciding anything", async () => {
    const { bridge, user } = await renderApp(threeVariations);
    await askForVariations(user);
    (document.activeElement as HTMLElement).blur();

    fireEvent.keyDown(window, { key: "2" });
    await waitFor(() => expect(selectedTab()).toBe("2 sparse"));

    await user.click(within(proposalBar()).getByRole("tab", { name: "3 high" }));
    await waitFor(() => expect(selectedTab()).toBe("3 high"));

    expect(variationsPicked(bridge)).toEqual([1, 2]);
    expect(bridge.acceptCalls).toEqual([]);
    expect(bridge.rejectCalls).toBe(0);
    expect(bridge.commands).toEqual([]);
  });

  it("accepts the variation that is selected, and the card says which", async () => {
    const { bridge, user } = await renderApp(threeVariations);
    const card = await askForVariations(user);
    (document.activeElement as HTMLElement).blur();
    fireEvent.keyDown(window, { key: "2" });
    await waitFor(() => expect(selectedTab()).toBe("2 sparse"));

    fireEvent.keyDown(window, { key: "Enter" });

    expect(await within(card).findByText("Accepted: sparse · Synth, 2 new, 1 removed")).toBeTruthy();
    const theOneProposal = 1;
    expect(bridge.acceptCalls).toEqual([theOneProposal]);
    expect(within(card).queryByRole("tab")).toBeNull();
  });

  it("works alongside A/B: flipping keeps the variation, and picking one plays the proposal", async () => {
    const { bridge, user } = await renderApp(threeVariations);
    await askForVariations(user);
    (document.activeElement as HTMLElement).blur();
    const hearing = () => screen.getByRole("status", { name: "Now hearing" }).textContent;

    fireEvent.keyDown(window, { key: "3" });
    await waitFor(() => expect(selectedTab()).toBe("3 high"));
    fireEvent.keyDown(window, { key: "a" });
    await waitFor(() => expect(hearing()).toMatch(/original/));
    expect(selectedTab()).toBe("3 high");

    fireEvent.keyDown(window, { key: "1" });
    await waitFor(() => expect(hearing()).toMatch(/proposal/));
    expect(selectedTab()).toBe("1 busy");
    expect(bridge.hearCalls).toEqual(["original"]);
  });

  it("counts what the variation accepted changed in its rows' own words, so the card's counts agree", async () => {
    const { user } = await renderApp(threeVariations);
    const card = await askForVariations(user);
    await user.click(within(proposalBar()).getByRole("tab", { name: "2 sparse" }));
    await waitFor(() => expect(selectedTab()).toBe("2 sparse"));

    await user.click(within(proposalBar()).getByRole("button", { name: "Accept" }));

    expect(await within(card).findByText("Accepted: sparse · Synth, 2 new, 1 removed")).toBeTruthy();
    expect(rowsOn(unfold(card))).toEqual(["Synth: 3 notes · 2 new, 1 removed"]);
  });

  it("names the variation the core applied, not the one the UI last showed", async () => {
    const { bridge, user } = await renderApp(threeVariations);
    const card = await askForVariations(user);
    const acceptedOnceTheCoreHadMovedToHigh = () => ({ project, notes: [ref(low)], accepted: true, variation: "high", tracks: [] });
    bridge.respondAccept = acceptedOnceTheCoreHadMovedToHigh;

    await user.click(within(proposalBar()).getByRole("button", { name: "Accept" }));

    expect(await within(card).findByText(/^Accepted: high/)).toBeTruthy();
  });

  it("counts the variation the core applied, not the one the UI last showed", async () => {
    const { bridge, user } = await renderApp(threeVariations);
    const card = await askForVariations(user);
    expect(rowsOn(unfold(card))).toEqual(["Synth: 3 notes · 2 new, 1 removed"]);
    const highsRow = { trackId: 1, picked: 2, name: "Synth", notes: 1, kinds: [{ kind: "new", notes: 1 }], summary: "A test change." };
    const acceptedOnceTheCoreHadMovedToHigh = () => ({ project, notes: [ref(low)], accepted: true, variation: "high", tracks: [highsRow] });
    bridge.respondAccept = acceptedOnceTheCoreHadMovedToHigh;

    await user.click(within(proposalBar()).getByRole("button", { name: "Accept" }));

    expect(await within(card).findByText("Accepted: high · Synth, 1 new")).toBeTruthy();
    expect(rowsOn(unfold(card))).toEqual(["Synth: 1 note · 1 new"]);
  });

  it("picking the variation already shown does nothing while it plays, and switches back to the proposal while the original plays", async () => {
    const { bridge, user } = await renderApp(threeVariations);
    await askForVariations(user);
    (document.activeElement as HTMLElement).blur();
    const hearing = () => screen.getByRole("status", { name: "Now hearing" }).textContent;

    fireEvent.keyDown(window, { key: "1" });
    await act(async () => {});
    expect(variationsPicked(bridge)).toEqual([]);

    fireEvent.keyDown(window, { key: "a" });
    await waitFor(() => expect(hearing()).toMatch(/original/));
    fireEvent.keyDown(window, { key: "1" });
    await waitFor(() => expect(hearing()).toMatch(/proposal/));
    expect(variationsPicked(bridge)).toEqual([0]);
  });

  it("leaves digits and A to the Grid menu when it has focus", async () => {
    const { bridge, user } = await renderApp(threeVariations);
    await askForVariations(user);
    const grid = screen.getByLabelText("Grid");
    grid.focus();

    fireEvent.keyDown(grid, { key: "2" });
    fireEvent.keyDown(grid, { key: "a" });
    await act(async () => {});

    expect(variationsPicked(bridge)).toEqual([]);
    expect(bridge.hearCalls).toEqual([]);
  });

  it("ignores number keys with no such variation, with a modifier, in the chat box, or with no proposal", async () => {
    const { bridge, user } = await renderApp(threeVariations);
    fireEvent.keyDown(window, { key: "1" });
    await askForVariations(user);

    await user.keyboard("2 bars");
    expect((await chatBox()).value).toBe("2 bars");
    (document.activeElement as HTMLElement).blur();
    fireEvent.keyDown(window, { key: "4" });
    fireEvent.keyDown(window, { key: "0" });
    fireEvent.keyDown(window, { key: "2", metaKey: true });
    await act(async () => {});

    expect(variationsPicked(bridge)).toEqual([]);
  });

  it("shows no tabs for a proposal with a single variation, and 1 does nothing", async () => {
    const { bridge, user } = await renderApp();
    const card = await askForEdit(user);
    expect(within(card).queryByRole("tab")).toBeNull();
    expect(within(card).queryByRole("tablist")).toBeNull();

    (document.activeElement as HTMLElement).blur();
    fireEvent.keyDown(window, { key: "1" });
    await act(async () => {});
    expect(variationsPicked(bridge)).toEqual([]);
  });

  it("starts a new proposal when variations are asked for again, the new answer's first write joining none", async () => {
    const more: Script[] = [asks(variation("v4", "busy"), variation("v5", "calm")), says("Two more.")];
    const { bridge, user } = await renderApp([...threeVariations, ...more]);
    const firstCard = await askForVariations(user);

    await user.keyboard("two more{Enter}");
    await screen.findByText("Two more.");

    const theNewAnswersWrites = bridge.writeCalls.slice(3);
    expect(theNewAnswersWrites.map((w) => [w.variation, w.into])).toEqual([
      ["busy", null],
      ["calm", 2],
    ]);
    const cards = screen.getAllByRole("group", { name: "Proposed change" });
    expect(cards).toHaveLength(2);
    expect(within(firstCard).getByText("Set aside · Replaced by a newer proposal")).toBeTruthy();
    expect(tabs().map((tab) => tab.textContent)).toEqual(["1 busy", "2 calm"]);
  });
});

describe("adding to a set of variations later", () => {
  const labelled = (id: string, label: string, extend: boolean): ToolCall => ({
    id,
    name: "write_notes",
    input: { track: "Synth", start_bar: 1, end_bar: 1, notes: BUSIER, variation: label, extend, summary: "A test change." },
  });

  it("puts a fourth variation in the same proposal and on the same card, under the message that first produced it", async () => {
    const { bridge, user } = await renderApp([
      asks(labelled("v1", "busy", false), labelled("v2", "sparse", false), labelled("v3", "high", false)),
      says("Here are three takes."),
      asks(labelled("v4", "low", true)),
      says("Added a fourth."),
    ]);
    await user.click(await chatBox());
    await user.keyboard("give me 3 variations{Enter}");
    await screen.findByText("Here are three takes.");

    await user.keyboard("add a fourth, lower{Enter}");
    await screen.findByText("Added a fourth.");

    expect(bridge.writeCalls.map((w) => [w.variation, w.into])).toEqual([
      ["busy", null],
      ["sparse", 1],
      ["high", 1],
      ["low", 1],
    ]);
    const cards = screen.getAllByRole("group", { name: "Proposed change" });
    expect(cards).toHaveLength(1);
    expect(cards[0].closest("[data-entry]")?.textContent).toContain("Here are three takes.");
    expect(within(proposalBar()).getAllByRole("tab").map((tab) => tab.textContent)).toEqual([
      "1 busy",
      "2 sparse",
      "3 high",
      "4 low",
    ]);
  });
});

describe("while Claude is still replying", () => {
  it("shows the proposal card to act on as soon as the notes are written, and keeps one card once the reply is finished", async () => {
    let finish = () => {};
    const finished = new Promise<void>((resolve) => (finish = resolve));
    let turns = 0;
    const slow: ModelProvider = {
      async *streamTurn(): AsyncIterable<ModelEvent> {
        turns += 1;
        if (turns === 1) {
          yield { type: "turn", turn: turn("", "tools", [writeCall]) };
          return;
        }
        yield { type: "text", delta: "I doubled " };
        await finished;
        yield { type: "text", delta: "the rhythm." };
        yield { type: "turn", turn: turn("I doubled the rhythm.") };
      },
    };
    const { bridge, user } = await renderApp([], slow);
    await user.click(await chatBox());
    await user.keyboard("make this busier{Enter}");

    const unfinishedReply = "I doubled";
    await screen.findByText(unfinishedReply);
    await screen.findByRole("group", { name: "Proposed change" });
    expect(within(proposalBar()).getByRole("button", { name: "Accept" })).toBeTruthy();
    expect(bridge.writeCalls).toHaveLength(1);

    await act(async () => finish());
    await screen.findByText("I doubled the rhythm.");
    const cards = screen.getAllByRole("group", { name: "Proposed change" });
    expect(cards).toHaveLength(1);
    expect(cards[0].closest("[data-entry]")?.textContent).toContain("I doubled the rhythm.");
  });
});

describe("keys that must not accept by accident", () => {
  it("leaves Enter to a focused button", async () => {
    const { bridge, user } = await renderApp();
    await askForEdit(user);

    within(proposalBar()).getByRole("button", { name: "Reject" }).focus();
    await user.keyboard("{Enter}");

    expect(bridge.acceptCalls).toEqual([]);
    expect(bridge.rejectCalls).toBe(1);
  });

  it("does not reject on Escape while a follow-up is being typed", async () => {
    const { bridge, user } = await renderApp();
    await askForEdit(user);

    await user.keyboard("actually{Escape}");

    expect(bridge.rejectCalls).toBe(0);
    expect((await chatBox()).value).toBe("actually");
  });

  it("ignores a held Enter, in the chat box and on the roll", async () => {
    const { bridge, user } = await renderApp();
    await askForEdit(user);

    fireEvent.keyDown(await chatBox(), { key: "Enter", repeat: true });
    (document.activeElement as HTMLElement).blur();
    fireEvent.keyDown(window, { key: "Enter", repeat: true });
    await act(async () => {});

    expect(bridge.acceptCalls).toEqual([]);
  });

  it("does not call a proposal accepted when the core no longer had it", async () => {
    const { bridge, user } = await renderApp();
    const card = await askForEdit(user);
    bridge.respondAccept = () => ({ project, notes: [], accepted: false, variation: null, tracks: [] });

    await user.click(within(proposalBar()).getByRole("button", { name: "Accept" }));

    expect(await within(card).findByText(/Discarded/)).toBeTruthy();
    expect(within(card).queryByText(/Accepted/)).toBeNull();
  });

  it("looks at the project again when a hand edit the user let set it aside is refused, since the core set the proposal aside first", async () => {
    const { bridge, canvas, user } = await renderApp();
    const card = await askForEdit(user);
    const fetchedBefore = bridge.projectCalls;
    bridge.respond = () => {
      bridge.setOpenProposalAside("handEdit");
      throw "the new note would start outside its clip";
    };

    await addNoteByHand(canvas, { clientX: GUTTER + 250, clientY: 230 });
    await answerDiscardPrompt(user, "Discard proposal");

    expect(await within(card).findByText(/Set aside by an edit/)).toBeTruthy();
    expect(bridge.projectCalls).toBe(fetchedBefore + 1);
  });
});

describe("a proposal that is overtaken", () => {
  it("is shown as set aside by an edit once a hand edit the user let discard it has set it aside in the core, and Enter no longer accepts it", async () => {
    const { bridge, canvas, user } = await renderApp();
    const card = await askForEdit(user);
    const answerAsTheFakeDoes = bridge.respond;
    bridge.respond = (command) => {
      bridge.setOpenProposalAside("handEdit");
      return answerAsTheFakeDoes(command);
    };

    await addNoteByHand(canvas, { clientX: GUTTER + 250, clientY: 230 });
    await answerDiscardPrompt(user, "Discard proposal");

    expect(bridge.commands).toHaveLength(1);
    expect(await within(card).findByText(/Set aside by an edit/)).toBeTruthy();
    fireEvent.keyDown(window, { key: "Enter" });
    expect(bridge.acceptCalls).toEqual([]);
  });

  it("is shown as replaced when Claude proposes again", async () => {
    const again: ToolCall = { ...writeCall, id: "w2" };
    const { user } = await renderApp([...proposes, asks(again), says("Second try.")]);
    const firstCard = await askForEdit(user);

    await user.keyboard("try again{Enter}");
    await screen.findByText("Second try.");

    const cards = screen.getAllByRole("group", { name: "Proposed change" });
    expect(cards).toHaveLength(2);
    expect(within(firstCard).getByText("Set aside · Replaced by a newer proposal")).toBeTruthy();
    expect(within(cards[1]).getByText("Proposal open in the piano roll")).toBeTruthy();
  });

  it("stays open after a single click on empty grid, which sends nothing", async () => {
    const { bridge, canvas, user } = await renderApp();
    const card = await askForEdit(user);

    await click(canvas, { clientX: GUTTER + 250, clientY: 230 }, { detail: 1 });

    expect(bridge.commands).toEqual([]);
    expect(bridge.rejectCalls).toBe(0);
    expect(within(proposalBar()).getByRole("button", { name: "Accept" })).toBeTruthy();
    expect(within(card).queryByText(/Discarded/)).toBeNull();
  });

  it("keeps selecting and clicking notes working while a proposal is open", async () => {
    const { bridge, canvas, user } = await renderApp();
    await askForEdit(user);

    await click(canvas, onLow);

    expect(screen.getByText("1 note selected")).toBeTruthy();
    expect(bridge.rejectCalls).toBe(0);
  });
});

describe("a section Claude writes and then lays out", () => {
  it("is one proposal: the copy joins what was written in the same answer, and the chat says what Claude is doing", async () => {
    const copyCall: ToolCall = {
      id: "c1",
      name: "copy_bars",
      input: { track: "", every_track: true, from_start_bar: 1, from_end_bar: 1, to_start_bar: 2, times: 1, variation: "", extend: false, on_top: false, summary: "A test change." },
    };
    const { bridge, user } = await renderApp([asks(writeCall), asks(copyCall), says("I doubled the rhythm in bar 1.")]);

    const card = await askForEdit(user);

    expect(bridge.copyCalls).toEqual([
      { track: null, toTrack: null, fromStartBar: 1, fromEndBar: 1, toStartBar: 2, toBeat: 0, times: 1, variation: null, into: 1, summary: "A test change.", onTop: false },
    ]);
    expect(bridge.proposalsOpened).toBe(1);
    expect(screen.getAllByRole("group", { name: "Proposed change" })).toEqual([card]);
  });
});
