import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { NotesWrite, ProjectSettings, SavedChatEntry } from "../bridge";
import type { ModelEvent, ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { low, project, ref, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";
import { proposalBar } from "../testing/proposalBar";

beforeEach(useFixedRollSize);
afterEach(cleanup);

type Fake = ReturnType<typeof createFakeBridge>;

const CURSOR = "Cursor";
const SONG = "Song";

const cursorsWrite: NotesWrite = { track: "Synth", startBar: 1, endBar: 1, notes: "1.1.000 D3 1/8 v100", variation: null, into: null, summary: "A busier bar." };

const fasterTempo: ProjectSettings = {
  timeSignature: null,
  lengthBars: null,
  cycleStartBar: null,
  cycleEndBar: null,
  cycleStartBeat: null,
  cycleEndBeat: null,
  cycleOn: null,
  tempoBpm: 126,
  key: null,
  clearKey: false,
  masterVolume: null,
};

const assistantsWrite: ToolCall = {
  id: "w1",
  name: "write_notes",
  input: { track: "Synth", start_bar: 1, end_bar: 1, notes: "1.1.000 D3 1/8 v100", variation: "", extend: false, summary: "A test change." },
};

async function renderApp(scripts: Script[] = [], setUp: (bridge: Fake) => void = () => {}) {
  const bridge = createFakeBridge(project);
  bridge.nextProposal = {
    range: { startTick: 0, endTick: 3_840 },
    removed: [ref(low)],
    added: [{ pitch: 50, startTick: 0, durationTicks: 480, velocity: 100, lyric: "" }],
  };
  setUp(bridge);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

const proposalCards = () => screen.queryAllByRole("group", { name: "Proposed change" });
const settingsCards = () => screen.queryAllByRole("group", { name: "Project changed" });
const entryHolding = (card: HTMLElement) => card.closest("[data-entry]") as HTMLElement;

async function cursorProposes(bridge: Fake) {
  await act(() => bridge.outsideWrites(CURSOR, cursorsWrite));
  return (await screen.findAllByRole("group", { name: "Proposed change" })).at(-1) as HTMLElement;
}

function held(): { release(): void; until: Promise<void> } {
  let release = () => {};
  const until = new Promise<void>((resolve) => (release = resolve));
  return { release, until };
}

function heldThen(hold: Promise<void>, events: ModelEvent[]): Script {
  return async function* () {
    await hold;
    yield* events;
  };
}

describe("an outside app's proposal", () => {
  it("shows as the usual card under From <app>, and accepting it applies its notes", async () => {
    const { bridge, user } = await renderApp();

    const card = await cursorProposes(bridge);

    expect(entryHolding(card).textContent).toContain("From Cursor");
    expect(within(proposalBar()).getByRole("button", { name: "Accept" })).toBeTruthy();
    await user.click(within(proposalBar()).getByRole("button", { name: "Accept" }));
    expect(bridge.acceptCalls).toEqual([1]);
    expect(await within(card).findByText(/Accepted/)).toBeTruthy();
  });

  it("joins one card while the app goes on writing into it", async () => {
    const { bridge } = await renderApp();
    await cursorProposes(bridge);

    await act(() => bridge.outsideWrites(CURSOR, { ...cursorsWrite, into: 1 }));

    expect(proposalCards()).toHaveLength(1);
    expect(screen.getAllByText("From Cursor")).toHaveLength(1);
  });

  it("brought back by the app shows under From <app>, and the old card reads Brought back below", async () => {
    const { bridge, user } = await renderApp();
    const old = await cursorProposes(bridge);
    await user.click(within(proposalBar()).getByRole("button", { name: "Reject" }));
    await within(old).findByText("Set aside · Rejected");

    await act(() => bridge.outsideBringsBack(CURSOR, 1));

    expect(await within(old).findByText("Brought back below")).toBeTruthy();
    const live = proposalCards().at(-1) as HTMLElement;
    expect(live).not.toBe(old);
    expect(entryHolding(live).textContent).toContain("From Cursor");
    expect(within(proposalBar()).getByRole("button", { name: "Accept" })).toBeTruthy();
  });

  it("scrolls the chat to its card when the user has scrolled up", async () => {
    const { bridge } = await renderApp([says("A first answer.")]);
    const list = document.querySelector<HTMLElement>(".chat-messages") as HTMLElement;
    let top = 0;
    Object.defineProperty(list, "clientHeight", { configurable: true, get: () => 50 });
    Object.defineProperty(list, "scrollHeight", { configurable: true, get: () => 1_000 });
    Object.defineProperty(list, "scrollTop", {
      configurable: true,
      get: () => top,
      set: (to: number) => {
        top = to;
      },
    });
    const scrollTo = (to: number) => {
      list.scrollTop = to;
      fireEvent.scroll(list);
    };
    scrollTo(1_000);
    scrollTo(0);

    await cursorProposes(bridge);

    await waitFor(() => expect(list.scrollTop).toBe(1_000));
    expect(screen.queryByRole("button", { name: "New message ↓" })).toBeNull();
  });

  it("arriving mid-reply shows at once, and SAW's assistant's proposal is set aside", async () => {
    const reply = held();
    const { bridge, user } = await renderApp([asks(assistantsWrite), heldThen(reply.until, says("I doubled the rhythm."))]);
    await user.click(await screen.findByLabelText("Ask Claude"));
    await user.keyboard("make it busier{Enter}");
    await waitFor(() => expect(bridge.writeCalls).toHaveLength(1));

    const outside = await cursorProposes(bridge);

    expect(entryHolding(outside).textContent).toContain("From Cursor");
    expect(within(proposalBar()).getByRole("button", { name: "Accept" })).toBeTruthy();
    await act(async () => reply.release());
    await screen.findByText("I doubled the rhythm.");
    const [assistants] = proposalCards().filter((card) => card !== outside);
    expect(entryHolding(assistants).textContent).toContain("I doubled the rhythm.");
    expect(within(assistants).getByText("Set aside · Replaced by a newer proposal")).toBeTruthy();
    expect(within(proposalBar()).getByRole("button", { name: "Accept" })).toBeTruthy();
  });
});

describe("an outside app's change to the settings", () => {
  it("shows as a named, undoable card", async () => {
    const { bridge, user } = await renderApp();

    await act(() => bridge.outsideSets(CURSOR, fasterTempo));

    const [card] = await screen.findAllByRole("group", { name: "Project changed" });
    expect(entryHolding(card).textContent).toContain("From Cursor");
    expect(within(card).getByText("Tempo 120 → 126 bpm")).toBeTruthy();
    await user.click(within(card).getByRole("button", { name: "Undo" }));
    expect(bridge.stepUndoCalls).toEqual([1]);
  });

  it("joins the app's last entry, until something else is said", async () => {
    const { bridge, user } = await renderApp([says("Sure.")]);
    await act(() => bridge.outsideSets(CURSOR, fasterTempo));
    await act(() => bridge.outsideSets(CURSOR, { ...fasterTempo, tempoBpm: 130 }));
    expect(screen.getAllByText("From Cursor")).toHaveLength(1);

    await askClaude(user, "thanks", "Sure.");
    await act(() => bridge.outsideSets(CURSOR, { ...fasterTempo, tempoBpm: 100 }));

    expect(screen.getAllByText("From Cursor")).toHaveLength(2);
    expect(settingsCards().map((card) => within(card).getAllByRole("list").length)).toEqual([2, 1]);
  });
});

describe("outside cards in the saved chat", () => {
  it("keep the app's name when saved and reopened", async () => {
    const { bridge } = await renderApp([], (b) => (b.savedAs = SONG));
    await act(() => bridge.outsideSets(CURSOR, fasterTempo));

    await waitFor(() =>
      expect(bridge.chats[SONG]).toEqual([
        { from: "notice", text: "From Cursor", app: CURSOR, settings: [{ changes: ["Tempo 120 → 126 bpm"], undone: false }] },
      ]),
    );
    cleanup();
    await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);

    const [card] = await screen.findAllByRole("group", { name: "Project changed" });
    expect(entryHolding(card).textContent).toContain("From Cursor");
  });

  it("an old chat, saved before outside apps, still opens", async () => {
    const old: SavedChatEntry[] = [{ from: "user", text: "make it faster" }, { from: "claude", text: "Done.", settings: [{ changes: ["Tempo 120 → 126 bpm"], undone: false }] }];
    await renderApp([], (b) => {
      b.savedAs = SONG;
      b.chats[SONG] = old;
    });

    expect(await screen.findByText("Done.")).toBeTruthy();
    expect(screen.queryByText(/From /)).toBeNull();
  });
});

describe("SAW's assistant", () => {
  it("is told how an app's open proposal shows to the user", async () => {
    const { provider, user } = await renderApp([says("Cursor's take is open.")]);

    await askClaude(user, "what is open?", "Cursor's take is open.");

    expect(provider.requests[0].system).toContain("an app the user connected to SAW proposed the open change");
  });
});
