import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { SavedChatEntry } from "../bridge";
import type { ModelEvent, ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

type Fake = ReturnType<typeof createFakeBridge>;

const SONG = "Song";

const writes = (id: string, bar: number): ToolCall => ({
  id,
  name: "write_notes",
  input: { track: "Synth", start_bar: bar, end_bar: bar + 3, notes: "", variation: "", extend: false, summary: "A test change." },
});
const reads: ToolCall = { id: "r1", name: "read_region", input: { start_bar: 1, end_bar: 4 } };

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

async function renderApp(scripts: Script[], setUp: (bridge: Fake) => void = () => {}) {
  const bridge = createFakeBridge(project);
  setUp(bridge);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, user: userEvent.setup() };
}

async function send(user: ReturnType<typeof userEvent.setup>, text: string) {
  await user.click(await screen.findByLabelText("Ask Claude"));
  await user.keyboard(`${text}{Enter}`);
}

const stepLists = () => screen.queryAllByRole("group", { name: "Steps Claude took" });
const stepsIn = (list: HTMLElement) => within(list).queryAllByRole("listitem").map((item) => item.textContent);
const foldedLine = (list: HTMLElement) => list.querySelector("summary")?.textContent;

describe("the step list under Claude's reply", () => {
  it("grows step by step while Claude works, and stays once the reply ends", async () => {
    const second = held();
    const third = held();
    const { user } = await renderApp([asks(reads), heldThen(second.until, asks(writes("w1", 1))), heldThen(third.until, says("Done."))]);

    await send(user, "write the synth");

    await waitFor(() => expect(stepLists().map(stepsIn)).toEqual([["Read bars 1 to 4"]]));
    await act(async () => second.release());
    await waitFor(() => expect(stepLists().map(stepsIn)).toEqual([["Read bars 1 to 4", "Wrote Synth, bars 1 to 4"]]));
    await act(async () => third.release());
    await screen.findByText("Done.");
    const [kept] = stepLists();
    expect(stepsIn(kept)).toEqual(["Read bars 1 to 4", "Wrote Synth, bars 1 to 4"]);
    expect(kept.closest("[data-entry]")?.textContent).toContain("Done.");
    expect(stepLists()).toHaveLength(1);
  });

  it("is folded to a one-line summary, and opens to every step", async () => {
    const { user } = await renderApp([asks(reads, writes("w1", 1), writes("w2", 5)), says("Done.")]);
    await askClaude(user, "write the synth", "Done.");

    const [list] = stepLists();
    expect((list as HTMLDetailsElement).open).toBe(false);
    expect(foldedLine(list)).toBe("3 steps: read bars 1 to 4; wrote Synth, bars 1 to 4…");

    await user.click(within(list).getByText(/^3 steps/));
    expect((list as HTMLDetailsElement).open).toBe(true);
    expect(stepsIn(list)).toEqual(["Read bars 1 to 4", "Wrote Synth, bars 1 to 4", "Wrote Synth, bars 5 to 8"]);
  });

  it("is not shown under a reply that took no steps", async () => {
    const { user } = await renderApp([says("Two notes.")]);
    await askClaude(user, "what is here?", "Two notes.");
    expect(stepLists()).toEqual([]);
  });
});

describe("the step list saved with the chat", () => {
  it("is saved with the reply it sits under", async () => {
    const { bridge, user } = await renderApp([asks(reads), says("Two notes.")], (b) => (b.savedAs = SONG));
    await askClaude(user, "what is here?", "Two notes.");
    await waitFor(() =>
      expect(bridge.chats[SONG]).toEqual([
        { from: "user", text: "what is here?" },
        { from: "claude", text: "Two notes.", steps: ["Read bars 1 to 4"] },
      ]),
    );
  });

  it("shows in a reopened project's earlier conversation, and a chat saved without one opens as before", async () => {
    const earlier: SavedChatEntry[] = [
      { from: "user", text: "what is here?" },
      { from: "claude", text: "Two notes.", steps: ["Read bars 1 to 4", "Wrote Synth, bars 1 to 4"] },
      { from: "user", text: "and now?" },
      { from: "claude", text: "Still two." },
    ];
    await renderApp([], (b) => {
      b.savedAs = SONG;
      b.chats[SONG] = earlier;
    });

    await screen.findByText("Still two.");
    const [list] = stepLists();
    expect(stepLists()).toHaveLength(1);
    expect(foldedLine(list)).toBe("2 steps: read bars 1 to 4; wrote Synth, bars 1 to 4");
    expect(stepsIn(list)).toEqual(["Read bars 1 to 4", "Wrote Synth, bars 1 to 4"]);
    expect(list.closest("[data-entry]")?.textContent).toContain("Two notes.");
  });

  it("keeps an old step's words, saved before a write's step named its variation", async () => {
    const before = "Wrote Pluck, bars 89 to 96";
    await renderApp([], (b) => {
      b.savedAs = SONG;
      b.chats[SONG] = [
        { from: "user", text: "two takes" },
        { from: "claude", text: "Two takes.", steps: [before, before] },
      ];
    });

    await screen.findByText("Two takes.");
    expect(stepsIn(stepLists()[0])).toEqual([before, before]);
  });
});

describe("the steps of a proposal with variations", () => {
  it("name each write's variation", async () => {
    const take = (id: string, variation: string): ToolCall => ({ ...writes(id, 1), input: { ...(writes(id, 1).input as object), variation } });
    const { user } = await renderApp([asks(take("w1", "busy"), take("w2", "background")), says("Two takes.")]);
    await askClaude(user, "two takes", "Two takes.");

    expect(stepsIn(stepLists()[0])).toEqual(["Wrote Synth, bars 1 to 4 (busy)", "Wrote Synth, bars 1 to 4 (background)"]);
  });
});

const copies: ToolCall = {
  id: "c1",
  name: "copy_bars",
  input: { track: "", every_track: true, from_start_bar: 1, from_end_bar: 1, to_start_bar: 2, times: 1, variation: "", extend: false, on_top: false, summary: "A test change." },
};
const addsABass: ToolCall = { id: "t1", name: "change_track", input: { operation: "add", track: null, name: null, sound: "bass" } };
const splits: ToolCall = { id: "k1", name: "change_clip", input: { operation: "split", track: "Synth", bar: 2 } };
const REFUSED = "nothing was changed: a test refusal.";

describe("a step whose call was refused", () => {
  it.each<[string, ToolCall, (bridge: Fake) => void, string]>([
    ["write_notes", writes("w1", 1), (b) => (b.refuseWrite = REFUSED), "Couldn't write Synth, bars 1 to 4"],
    ["copy_bars", copies, (b) => (b.refuseCopy = REFUSED), "Couldn't copy bar 1 to bar 2"],
    ["change_track", addsABass, (b) => (b.refuseTrackChange = REFUSED), "Couldn't add a bass track"],
    ["change_clip", splits, (b) => (b.refuseClipChange = REFUSED), "Couldn't split the Synth clip at bar 2"],
  ])("reads as not done for a refused %s, beside a step that went through", async (_, refused, refuse, words) => {
    const { user } = await renderApp([asks(reads, refused), says("That didn't work.")], refuse);
    await askClaude(user, "do it", "That didn't work.");

    const [list] = stepLists();
    expect(stepsIn(list)).toEqual(["Read bars 1 to 4", words]);
  });

  it("reads as done for the same calls when they go through", async () => {
    const { user } = await renderApp([asks(writes("w1", 1), copies, addsABass, splits), says("Done.")]);
    await askClaude(user, "do it", "Done.");

    const [list] = stepLists();
    expect(stepsIn(list)).toEqual(["Wrote Synth, bars 1 to 4", "Copied bar 1 to bar 2", "Added a bass track", "Split the Synth clip at bar 2"]);
  });

  it("is saved, and reopens, in the words of a step not done", async () => {
    const first = await renderApp([asks(reads, writes("w1", 1)), says("That didn't work.")], (b) => {
      b.savedAs = SONG;
      b.refuseWrite = REFUSED;
    });
    await askClaude(first.user, "write the synth", "That didn't work.");
    const steps = ["Read bars 1 to 4", "Couldn't write Synth, bars 1 to 4"];
    await waitFor(() => expect(first.bridge.chats[SONG]?.at(-1)).toEqual({ from: "claude", text: "That didn't work.", steps }));
    const saved = first.bridge.chats[SONG];
    cleanup();

    await renderApp([], (b) => {
      b.savedAs = SONG;
      b.chats[SONG] = saved;
    });
    await screen.findByText("That didn't work.");
    const [list] = stepLists();
    expect(foldedLine(list)).toBe("2 steps: read bars 1 to 4; couldn't write Synth, bars 1 to 4");
    expect(stepsIn(list)).toEqual(steps);
  });
});
