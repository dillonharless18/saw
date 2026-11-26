// Seam: the chat panel through the app, with the bridge and the model
// provider faked. Stopping a reply in flight, and sending over one.

import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import { stoppedNote } from "../model/chat";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { low, project, ref, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, stalls, turn, type Script } from "../testing/scriptedProvider";
import { unsavedPrompt } from "../testing/unsavedPrompt";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const STOPPED = "You stopped this reply.";

async function renderApp(...scripts: Script[]) {
  const bridge = createFakeBridge(project);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

const chatBox = () => screen.findByLabelText("Ask Claude") as Promise<HTMLTextAreaElement>;

async function send(user: ReturnType<typeof userEvent.setup>, text: string) {
  await user.click(await chatBox());
  await user.keyboard(`${text}{Enter}`);
}

const stopButton = () => screen.queryByRole("button", { name: "Stop" });
/**
 * Whether the app is holding New back because Claude is answering: asks for
 * a new project the way the user would, and puts the dialog away if it came.
 */
async function newIsHeldBack(user: ReturnType<typeof userEvent.setup>) {
  await user.keyboard("{Meta>}n{/Meta}");
  const offered = screen.queryByRole("dialog", { name: "New project" }) !== null || unsavedPrompt() !== null;
  if (offered) await user.keyboard("{Escape}");
  return !offered;
}

/** The text of every message in the chat, in order. */
const said = () => [...document.querySelectorAll("[data-entry]")].map((entry) => entry.textContent);

describe("stopping a reply", () => {
  it("offers Stop only while Claude is answering", async () => {
    const { user } = await renderApp(says("Done."));
    expect(stopButton()).toBeNull();

    await send(user, "what is here?");
    await screen.findByText("Done.");

    expect(stopButton()).toBeNull();
  });

  it("stops with the button, keeping what had arrived", async () => {
    const { user } = await renderApp(stalls("Two notes, ", "a fif"));
    await send(user, "what is here?");
    await screen.findByText("Two notes, a fif");

    await user.click(stopButton() as HTMLElement);

    await screen.findByText(STOPPED);
    expect(said()).toEqual(["what is here?", "Two notes, a fif", STOPPED]);
    expect(stopButton()).toBeNull();
    // The app is no longer waiting on Claude.
    expect(await newIsHeldBack(user)).toBe(false);
  });

  it("stops with Escape in the question box, keeping a draft", async () => {
    const { user } = await renderApp(stalls("Thinking it thr"));
    await send(user, "what is here?");
    await screen.findByText("Thinking it thr");

    await user.keyboard("and another thing{Escape}");

    await screen.findByText(STOPPED);
    expect((await chatBox()).value).toBe("and another thing");
  });

  it("stops with ⌘. from anywhere", async () => {
    const { user } = await renderApp(stalls("Thinking it thr"));
    await send(user, "what is here?");
    await screen.findByText("Thinking it thr");
    (await chatBox()).blur();

    await user.keyboard("{Meta>}.{/Meta}");

    await screen.findByText(STOPPED);
  });

  it("says so when nothing had arrived yet", async () => {
    const { user } = await renderApp(stalls());
    await send(user, "what is here?");
    await waitFor(() => expect(stopButton()).toBeTruthy());

    await user.click(stopButton() as HTMLElement);

    await screen.findByText(STOPPED);
    expect(said()).toEqual(["what is here?", STOPPED]);
  });

  it("tells Claude what was stopped when the next question is asked", async () => {
    const { user, provider } = await renderApp(stalls("Two notes, a fif"), says("In C."));
    await send(user, "what is here?");
    await screen.findByText("Two notes, a fif");
    await user.click(stopButton() as HTMLElement);
    await screen.findByText(STOPPED);

    await send(user, "what key?");
    await screen.findByText("In C.");

    const sent = provider.requests[1].messages;
    expect(sent.map((m) => m.role)).toEqual(["user", "user", "user"]);
    expect(sent[0]).toHaveProperty("text", expect.stringContaining("what is here?"));
    expect(sent[1]).toEqual({ role: "user", text: stoppedNote("Two notes, a fif") });
    expect(sent[2]).toHaveProperty("text", expect.stringContaining("what key?"));
  });

  it("keeps a settings change Claude had already made, with its card", async () => {
    const { user, bridge } = await renderApp(
      asks({ id: "t1", name: "set_project", input: { length_bars: null, loop_start_bar: null, loop_end_bar: null, tempo_bpm: 90 } }),
      stalls("Slowed it"),
    );
    await send(user, "slow it down");
    await screen.findByText("Slowed it");

    await user.click(stopButton() as HTMLElement);
    await screen.findByText(STOPPED);

    expect(bridge.settingsCalls).toHaveLength(1);
    expect(screen.getByRole("group", { name: "Project changed" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Undo" })).toBeTruthy();
  });
});

describe("stopping a reply that had already done something", () => {
  const slowDown = { id: "t1", name: "set_project", input: { length_bars: null, loop_start_bar: null, loop_end_bar: null, tempo_bpm: 90 } };
  const writeNotes = {
    id: "w1",
    name: "write_notes",
    input: { track: "Synth", start_bar: 1, end_bar: 1, notes: "1.1.000 D3 1/8 v100", variation: null, extend: false },
  };

  it("keeps everything that was on screen, not only the last part", async () => {
    const { user } = await renderApp(
      [
        { type: "text", delta: "I'll slow it down. " },
        { type: "turn", turn: turn("I'll slow it down. ", "tools", [slowDown]) },
      ],
      stalls("Done, it"),
    );
    await send(user, "slow it down");
    await screen.findByText("I'll slow it down. Done, it");

    await user.click(stopButton() as HTMLElement);
    await screen.findByText(STOPPED);

    expect(said()[1]).toContain("I'll slow it down. Done, it");
  });

  it("leaves a proposal Claude had written open, with its card", async () => {
    const { user, bridge } = await renderApp(asks(writeNotes), stalls("I doubled"));
    bridge.nextProposal = {
      range: { startTick: 0, endTick: 3_840 },
      removed: [ref(low)],
      added: [{ pitch: 50, startTick: 0, durationTicks: 480, velocity: 100 }],
    };
    await send(user, "make this busier");
    await screen.findByText("I doubled");

    // Escape in the empty box stops the reply; it does not reject the proposal.
    await user.keyboard("{Escape}");
    await screen.findByText(STOPPED);

    expect(bridge.rejectCalls).toBe(0);
    const cards = screen.getAllByRole("group", { name: "Proposed change" });
    expect(cards).toHaveLength(1);
    expect(within(cards[0]).getByRole("button", { name: "Accept" })).toBeTruthy();
    expect(cards[0].closest("[data-entry]")?.textContent).toContain("I doubled");
  });

  it("puts the keyboard back in the question box after Stop", async () => {
    const { user } = await renderApp(stalls("Thinking it thr"));
    await send(user, "what is here?");
    await screen.findByText("Thinking it thr");

    await user.click(stopButton() as HTMLElement);
    await screen.findByText(STOPPED);

    expect(document.activeElement).toBe(await chatBox());
  });

  it("stops with ⌘. even while the unsaved-changes prompt is up", async () => {
    const { user, bridge } = await renderApp(stalls("Thinking it thr"));
    await send(user, "what is here?");
    await screen.findByText("Thinking it thr");
    act(() => bridge.requestQuit());
    await screen.findByRole("alertdialog", { name: "Unsaved changes" });

    await user.keyboard("{Meta>}.{/Meta}");

    await screen.findByText(STOPPED);
  });
});

describe("sending while Claude is answering", () => {
  it("stops the reply and sends the new message at once", async () => {
    const { user, provider } = await renderApp(stalls("Two notes, a fif"), says("In C."));
    await send(user, "what is here?");
    await screen.findByText("Two notes, a fif");

    await send(user, "never mind, what key?");

    await screen.findByText("In C.");
    expect(said()).toEqual(["what is here?", "Two notes, a fif", STOPPED, "never mind, what key?", "In C."]);
    expect(provider.requests).toHaveLength(2);
    expect(provider.requests[1].messages.at(-2)).toEqual({ role: "user", text: stoppedNote("Two notes, a fif") });
    expect(stopButton()).toBeNull();
  });

  it("keeps the app waiting on Claude from one reply to the next", async () => {
    const { user } = await renderApp(stalls("One"), stalls("Two"));
    await send(user, "first");
    await screen.findByText("One");

    await send(user, "second");
    await screen.findByText("Two");

    expect(await newIsHeldBack(user)).toBe(true);
    expect(stopButton()).toBeTruthy();
    await user.click(stopButton() as HTMLElement);
    await waitFor(() => expect(stopButton()).toBeNull());
    expect(await newIsHeldBack(user)).toBe(false);
    expect(said()).toEqual(["first", "One", STOPPED, "second", "Two", STOPPED]);
  });

  it("goes on taking messages, each stopping the one before", async () => {
    const { user, provider } = await renderApp(stalls("One"), stalls("Two"), says("Third answered."));
    await send(user, "first");
    await screen.findByText("One");
    await send(user, "second");
    await screen.findByText("Two");

    await send(user, "third");

    await screen.findByText("Third answered.");
    expect(said()).toEqual(["first", "One", STOPPED, "second", "Two", STOPPED, "third", "Third answered."]);
    expect(provider.requests).toHaveLength(3);
    expect(await newIsHeldBack(user)).toBe(false);
  });
});
