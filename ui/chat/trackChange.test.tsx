// Seam: Claude changing the project's tracks (adding one, renaming, deleting,
// changing what one plays), from prompt to tool call to the card in the chat
// and its Undo, through the UI.
//
// The bridge is faked at the IPC boundary (it plays the Rust core) and the
// model provider is scripted. The tool loop, the change_track tool, the chat
// panel and the track list run for real.

import { act, cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ToolCall } from "../model/provider";
import { createFakeBridge, SOUNDS } from "../testing/fakeBridge";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

/** A change_track call with every field, as strict tool use sends it. */
const trackCall = (id: string, input: object): ToolCall => ({
  id,
  name: "change_track",
  input: { operation: "add", track: null, name: null, sound: "none", ...input },
});
/** Claude adds a bass track, then says so. */
const addsABass: Script[] = [asks(trackCall("t1", { operation: "add", sound: "bass" })), says("I added a bass track.")];
/** The step the fake core gives its first change. */
const FIRST_STEP = 1;

async function renderApp(scripts: Script[] = addsABass, bridge = createFakeBridge(project) /* one track, "Synth" */) {
  const provider = createScriptedProvider(...scripts);
  render(<App bridge={bridge} createProvider={() => provider} />);
  await screen.findByLabelText("Piano roll");
  await act(async () => {});
  return { bridge, provider, user: userEvent.setup() };
}

async function ask(user: ReturnType<typeof userEvent.setup>, question: string, reply: string) {
  await user.click(await screen.findByLabelText("Ask Claude"));
  await user.keyboard(`${question}{Enter}`);
  await screen.findByText(reply);
}

const card = () => screen.findByRole("group", { name: "Project changed" });
const trackNames = () =>
  [...screen.getByRole("navigation", { name: "Tracks" }).querySelectorAll("button.track")].map((button) => button.textContent);

describe("a track Claude adds", () => {
  it("is there at once, in the track list, with a card under the reply saying so", async () => {
    const { bridge, provider, user } = await renderApp();

    await ask(user, "I need a bass", "I added a bass track.");

    expect(bridge.trackChanges).toEqual([{ type: "add", name: null, sound: "bass" }]);
    expect(trackNames()).toEqual(["Synth", "Bass"]);
    const shown = await card();
    expect(within(shown).getByText('Added the track "Bass" (Bass)')).toBeTruthy();
    expect(shown.closest("[data-entry]")?.textContent).toContain("I added a bass track.");
    // Nothing waited to be accepted, and Claude is told what happened.
    expect(screen.queryByRole("group", { name: "Proposed change" })).toBeNull();
    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [{ callId: "t1", content: 'Done: Added the track "Bass" (Bass).', isError: false }],
    });
  });

  it("is offered to Claude with the sounds the core has", async () => {
    const { provider, user } = await renderApp();

    await ask(user, "I need a bass", "I added a bass track.");

    const offered = provider.requests[0].tools.find((tool) => tool.name === "change_track")?.inputSchema as {
      properties: { sound: { enum: unknown[] } };
    };
    expect(offered.properties.sound.enum).toEqual([...SOUNDS.map((sound) => sound.id), "none"]);
  });

  it("is undone, exactly, by the card's Undo button", async () => {
    const { bridge, user } = await renderApp();
    await ask(user, "I need a bass", "I added a bass track.");

    await user.click(within(await card()).getByRole("button", { name: "Undo" }));

    expect(bridge.stepUndoCalls).toEqual([FIRST_STEP]);
    const shown = await card();
    expect(within(shown).queryByRole("button", { name: "Undo" })).toBeNull();
    expect(within(shown).getByText(/Undone/)).toBeTruthy();
  });
});

describe("the other changes Claude makes to the tracks", () => {
  it("each take effect at once and each have a card under the reply", async () => {
    const setsUp: Script[] = [
      asks(trackCall("t1", { operation: "add", sound: "drums", name: "Kit" })),
      asks(trackCall("t2", { operation: "rename", track: "Synth", name: "Keys" })),
      asks(trackCall("t3", { operation: "set_sound", track: "Keys", sound: "epiano" })),
      says("Set up."),
    ];
    const { bridge, user } = await renderApp(setsUp);

    await ask(user, "drums, and make the synth an electric piano called Keys", "Set up.");

    expect(bridge.trackChanges).toEqual([
      { type: "add", name: "Kit", sound: "drums" },
      { type: "rename", track: "Synth", name: "Keys" },
      { type: "setSound", track: "Keys", sound: "epiano" },
    ]);
    expect(trackNames()).toEqual(["Keys", "Kit"]);
    expect((screen.getByRole("combobox", { name: "Keys: sound" }) as HTMLSelectElement).value).toBe("epiano");
    const cards = await screen.findAllByRole("group", { name: "Project changed" });
    expect(cards).toHaveLength(3);
    expect(within(cards[0]).getByText('Added the track "Kit" (Drums)')).toBeTruthy();
    expect(within(cards[1]).getByText('Renamed the track "Synth" to "Keys"')).toBeTruthy();
    expect(within(cards[2]).getByText('The track "Keys" plays Electric piano')).toBeTruthy();
    // Each is its own undo step, taken back last first: the latest card is the one that offers Undo.
    expect(cards.map((each) => within(each).queryByRole("button", { name: "Undo" }) !== null)).toEqual([false, false, true]);
  });

  it("takes a track away when Claude deletes it", async () => {
    const twoTracks = createFakeBridge(project);
    twoTracks.respondTrackChange({ type: "add", name: "Spare", sound: "synth" });
    const { bridge, user } = await renderApp(
      [asks(trackCall("t1", { operation: "delete", track: "Spare" })), says("Deleted it.")],
      twoTracks,
    );

    await ask(user, "delete the Spare track", "Deleted it.");

    expect(bridge.trackChanges).toEqual([{ type: "delete", track: "Spare" }]);
    expect(trackNames()).toEqual(["Synth"]);
    expect(within(await card()).getByText('Deleted the track "Spare", which had no notes')).toBeTruthy();
  });
});

describe("a part asked for that there is no track for", () => {
  it("gets its track, and then its notes as a proposal on that track, in one reply", async () => {
    const addsThenWrites: Script[] = [
      asks(trackCall("t1", { operation: "add", sound: "bass" })),
      asks({
        id: "w1",
        name: "write_notes",
        input: { track: "Bass", start_bar: 1, end_bar: 1, notes: "1.1.000 C2 1/4 v100", variation: null, extend: false },
      }),
      says("I added a bass track and proposed a line on it."),
    ];
    const { bridge, user } = await renderApp(addsThenWrites);

    await ask(user, "give me a bassline", "I added a bass track and proposed a line on it.");

    expect(bridge.trackChanges).toEqual([{ type: "add", name: null, sound: "bass" }]);
    expect(bridge.writeCalls.map((write) => write.track)).toEqual(["Bass"]);
    // The track is there for good (with its card and Undo); the notes wait to be accepted.
    expect(within(await card()).getByText('Added the track "Bass" (Bass)')).toBeTruthy();
    expect(await screen.findByRole("group", { name: "Proposed change" })).toBeTruthy();
  });
});

describe("a change to the tracks that the core refuses", () => {
  it("goes back to Claude in the core's words, and no card is shown", async () => {
    const bridge = createFakeBridge(project);
    bridge.refuseTrackChange = 'nothing was changed: "Synth" is the only track, and a project keeps at least one.';
    const { provider, user } = await renderApp(
      [asks(trackCall("t1", { operation: "delete", track: "Synth" })), says("I can't: it is the only track.")],
      bridge,
    );

    await ask(user, "delete the synth track", "I can't: it is the only track.");

    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [{ callId: "t1", content: bridge.refuseTrackChange, isError: true }],
    });
    expect(screen.queryByRole("group", { name: "Project changed" })).toBeNull();
    expect(trackNames()).toEqual(["Synth"]);
  });
});

describe("what Claude is told about changing tracks", () => {
  it("is to add a track when none fits, and to delete one only when asked to in so many words", async () => {
    const { provider, user } = await renderApp();

    await ask(user, "I need a bass", "I added a bass track.");

    const told = provider.requests[0].system;
    expect(told).toContain("add one with the change_track tool and then propose the notes on it");
    expect(told).toContain("Delete a track only when the user has asked, in so many words, for that track to be deleted");
  });
});

describe("a track Claude mutes", () => {
  it("is muted at once, as the track list shows, with no card: it is not a step to undo", async () => {
    const mutes: Script[] = [
      asks({ id: "m1", name: "mix_track", input: { track: "Synth", muted: true, soloed: null, volume: null } }),
      says("I muted the synth."),
    ];
    const { bridge, user } = await renderApp(mutes);
    const mute = () => screen.getByRole("button", { name: "Synth: mute" });
    expect(mute().getAttribute("aria-pressed")).toBe("false");

    await ask(user, "mute the synth", "I muted the synth.");

    expect(bridge.mixCalls).toEqual([{ track: "Synth", muted: true, soloed: null, volumePercent: null }]);
    expect(mute().getAttribute("aria-pressed")).toBe("true");
    expect(screen.queryByRole("group", { name: "Project changed" })).toBeNull();
  });
});

describe("a track whose volume Claude sets", () => {
  it("has its fader moved there, even after the user has moved it by hand", async () => {
    const QUIETER = 40;
    const turnsDown: Script[] = [
      asks({ id: "m1", name: "mix_track", input: { track: "Synth", muted: null, soloed: null, volume: QUIETER } }),
      says("I turned the synth down."),
    ];
    const { user } = await renderApp(turnsDown);
    const fader = () => screen.getByRole("slider", { name: "Synth: volume" });
    // The user takes it to the bottom first, so the fader has held a position of its own.
    fader().focus();
    await user.keyboard("{Home}");
    await act(async () => {});
    expect(fader().getAttribute("aria-valuenow")).toBe("0");

    await ask(user, "turn the synth down a bit", "I turned the synth down.");

    expect(fader().getAttribute("aria-valuenow")).toBe(String(QUIETER));
  });
});

describe("what Claude is told about the mix", () => {
  it("is that it is not undone with Command-Z, and not to be touched unasked", async () => {
    const { provider, user } = await renderApp();

    await ask(user, "I need a bass", "I added a bass track.");

    const told = provider.requests[0].system;
    expect(told).toContain("Command-Z will not take it back");
    expect(told).toContain("Do not mute, solo or turn down a track the user did not ask about");
  });
});
